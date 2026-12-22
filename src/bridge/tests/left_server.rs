use super::auto_links::{auto_settings, core_with_members, found, found_on, link, members, named};
use super::discord_servers::manager_on;
use super::role_queue::{core_with_many_links, released, role_jobs, waiting_removals};
use super::roles::{read_members, role, synced_settings};
use super::*;

// A bridge pinned to SERVER with role sync, and a role that may use /kick.
fn pinned() -> (Settings, Kept) {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        bridge_server: Some(SERVER),
        role_permissions: vec![RolePermissions {
            role: role(OFFICER_ROLE),
            commands: vec!["kick".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
        ..kept
    };
    (settings, kept)
}

// The bot has its access, and the member list came.
fn pinned_core() -> (Core, Instant) {
    let (mut core, now) = core_with_bot_access(pinned());
    read_members(&mut core, now);
    (core, now)
}

fn left(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::RemovedFromServer(SERVER), now)
}

fn guild_line() -> Event {
    line("Guild > [VIP] Steve [Officer]: hi")
}

// Everything but what may leave while the server is left, so an action that is not in the list
// fails the tests.
fn requests(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| {
            !matches!(
                action,
                Action::SetReadiness(_)
                    | Action::SetAccountState(_)
                    | Action::Save(_)
                    | Action::Fetch(_)
                    | Action::SendInGame(_)
                    | Action::Respond { .. }
                    | Action::PanelRespond { .. }
                    | Action::Alert { channel: None, .. }
                    | Action::Audit { channel: None, .. }
            )
        })
        .collect()
}

fn none_of(actions: &[Action]) {
    assert_eq!(requests(actions), Vec::<&Action>::new());
}

fn forgets(actions: &[Action]) -> bool {
    (actions.iter()).any(|action| {
        matches!(
            action,
            Action::ForgetSettings(_)
                | Action::Save(Part::BridgeServer(_) | Part::RolePermissions(_))
        )
    })
}

// The roles that a sync run gives Steve once the bot is back, and the guild channel relays.
fn works_as_before(core: &mut Core, now: Instant) {
    let back = core.handle(bot_has_role_sync_permissions(), now);
    assert!(!forgets(&back), "{back:?}");
    assert!(
        back.contains(&Action::Save(Part::LeftServer(None))),
        "{back:?}"
    );
    let syncs = role_jobs(back);
    assert!(
        matches!(
            syncs.as_slice(),
            [Action::SyncRoles { add, in_run: true, .. }] if !add.is_empty()
        ),
        "{syncs:?}"
    );
    let relayed = core.handle(guild_line(), now);
    assert!(
        (relayed.iter()).any(|action| matches!(
            action,
            Action::PostChat(ChatPost { channel, .. }) if *channel == GUILD_CHANNEL
        )),
        "{relayed:?}"
    );
    // The role permission still counts: the role may use /kick and not /ban.
    let kick = core.handle(slash_with_roles("kick", 9, "k1", &[OFFICER_ROLE]), now);
    assert!(!format!("{kick:?}").contains("Not allowed"), "{kick:?}");
}

#[test]
fn a_removal_and_a_return_keep_the_settings() {
    let (mut core, now) = pinned_core();
    let removed = left(&mut core, now);
    assert_eq!(removed, [Action::Save(Part::LeftServer(Some(SERVER)))]);
    none_of(&core.handle(guild_line(), now));
    works_as_before(&mut core, now);
}

#[test]
fn a_restart_between_the_removal_and_the_return_keeps_the_mark_and_the_settings() {
    let (settings, kept) = pinned();
    let kept = Kept {
        left_server: Some(SERVER),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    none_of(&core.handle(Event::Servers(vec![OTHER_SERVER]), now));
    none_of(&core.handle(Event::Connected(Side::Discord), now));
    none_of(&read_members(&mut core, now));
    none_of(&core.handle(guild_line(), now));
    works_as_before(&mut core, now);
}

// An outage makes a server unavailable, and Discord still lists it among the bot's servers.
#[test]
fn a_server_missing_from_the_list_at_a_connection_counts_as_a_removal() {
    for (listed, posts) in [
        (vec![SERVER, OTHER_SERVER], true),
        (vec![OTHER_SERVER], false),
    ] {
        let (mut core, now) = connected_core_with(pinned());
        let saved = core.handle(Event::Servers(listed.clone()), now);
        let mark = Action::Save(Part::LeftServer(Some(SERVER)));
        assert_eq!(saved.contains(&mark), !posts, "{listed:?}");
        core.handle(Event::Connected(Side::Discord), now);
        let relayed = core.handle(guild_line(), now);
        assert_eq!(!requests(&relayed).is_empty(), posts, "{listed:?}");
    }
}

// The bot was removed while the gateway was down, and Discord did not resume the connection.
#[test]
fn a_new_connection_without_the_server_marks_it_once() {
    let (mut core, now) = pinned_core();
    core.handle(Event::Disconnected(Side::Discord), now);
    let mark = Action::Save(Part::LeftServer(Some(SERVER)));
    let first = core.handle(Event::Servers(vec![]), now);
    assert!(first.contains(&mark), "{first:?}");
    let second = core.handle(Event::Servers(vec![]), now);
    assert!(!second.contains(&mark), "{second:?}");
    none_of(&core.handle(guild_line(), now));
}

#[test]
fn a_variables_server_stays_and_no_other_server_takes_over() {
    let (settings, kept) = pinned();
    let (mut core, now) = core_with_bot_access((settings.with_server(Some(SERVER)), kept));
    read_members(&mut core, now);
    core.handle(access_on(OTHER_SERVER, BotAccess::default()), now);
    left(&mut core, now);
    none_of(&core.handle(guild_line(), now));
    let mut config = super::panel::member_press("open:overview", &[], &[], true, "t1");
    if let Event::SlashCommand(command) = &mut config {
        command.server = Some(OTHER_SERVER);
    }
    let refused = core.handle(config, now);
    assert!(
        matches!(
            refused.as_slice(),
            [Action::Respond {
                response: Response::PrivateCard(_),
                ..
            }]
        ),
        "{refused:?}"
    );
    works_as_before(&mut core, now);
}

// Without a /config, only the access of the server says which one holds the guild channel, and
// the removal takes that access away.
#[test]
fn a_server_known_by_its_guild_channel_is_marked_too() {
    let (settings, kept) = pinned();
    let kept = Kept {
        bridge_server: None,
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    read_members(&mut core, now);
    assert_eq!(
        left(&mut core, now),
        [Action::Save(Part::LeftServer(Some(SERVER)))]
    );
    none_of(&core.handle(guild_line(), now));
    works_as_before(&mut core, now);
}

#[test]
fn only_config_works_on_another_server_after_a_removal() {
    let (mut core, now) = pinned_core();
    left(&mut core, now);
    let mut status = slash("status", 9, "t1");
    if let Event::SlashCommand(command) = &mut status {
        command.server = Some(OTHER_SERVER);
    }
    let refused = core.handle(status, now);
    assert!(
        format!("{refused:?}").contains("This bridge belongs to another Discord server."),
        "{refused:?}"
    );
}

#[test]
fn no_role_job_leaves_while_the_server_is_left() {
    let (mut core, now) = pinned_core();
    left(&mut core, now);
    for text in [
        "[VIP] Steve was demoted from Officer to Member",
        "[VIP] Steve left the guild!",
        "[VIP] Steve joined the guild!",
    ] {
        none_of(&core.handle(line(text), now));
    }
    none_of(&read_members(&mut core, now));
    let unlinked = core.handle(super::accounts::unlink_slash(7, "", &[]), now);
    none_of(&unlinked);
    // The roles of the removed link leave once the bot is back.
    assert_eq!(waiting_removals(unlinked)[0].members[0].0, role(7));
    let back = role_jobs(core.handle(bot_has_role_sync_permissions(), now));
    assert!(
        matches!(
            back.as_slice(),
            [Action::SyncRoles { member, remove, .. }] if *member == role(7) && !remove.is_empty()
        ),
        "{back:?}"
    );
}

// The panels closed at the removal, but a press can still come from the server until its access
// ends.
#[test]
fn no_nickname_read_or_member_list_leaves_while_the_server_is_left() {
    use super::panel::{member_press, panel_press};
    let (settings, kept) = pinned();
    let (mut core, now) = core_with_bot_access((settings.with_sync_nicknames(false), kept));
    read_members(&mut core, now);
    let asks = |core: &mut Core| {
        let mut actions = Vec::new();
        for event in [
            member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
            panel_press("area:nicknames", &[], "b1"),
            panel_press("toggle:discord.sync_nicknames", &[], "b2"),
            panel_press("area:link_members", &[], "b3"),
        ] {
            actions.extend(core.handle(event, now));
        }
        actions
    };
    let before = asks(&mut core);
    assert!(
        (before.iter()).any(|action| matches!(action, Action::ReadNicknames { .. }))
            && (before.iter()).any(|action| matches!(action, Action::ReadServerMembers { .. })),
        "{before:?}"
    );
    left(&mut core, now);
    none_of(&asks(&mut core));
}

#[test]
fn no_member_search_leaves_while_the_server_is_left() {
    let profile = || fetched(Fetch::Player(POLARBLUNK), &named(Some("kwis.")));
    for (removed, searches) in [(false, 1), (true, 0)] {
        let (settings, kept) = auto_settings();
        let kept = Kept {
            bridge_server: Some(SERVER),
            ..kept
        };
        let (mut core, now) = core_with_members((settings, kept));
        core.handle(bot_has_role_sync_permissions(), now);
        if removed {
            left(&mut core, now);
        }
        let actions = core.handle(profile(), now);
        let found = (actions.iter())
            .filter(|action| matches!(action, Action::FindMember { .. }))
            .count();
        assert_eq!(found, searches, "{actions:?}");
    }
}

#[test]
fn a_member_found_after_the_removal_gets_no_link() {
    let (settings, kept) = auto_settings();
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept
    };
    let (mut core, now) = core_with_members((settings, kept));
    core.handle(bot_has_role_sync_permissions(), now);
    core.handle(
        fetched(Fetch::Player(POLARBLUNK), &named(Some("kwis."))),
        now,
    );
    left(&mut core, now);
    let actions = core.handle(found("kwis.", Some(9)), now);
    assert!(
        !(actions.iter()).any(|action| matches!(action, Action::Save(Part::Links(_)))),
        "{actions:?}"
    );
}

// The answer names a member of the old server, so the player gets a new check on the new one.
#[test]
fn a_member_found_on_the_old_server_gets_no_link_on_the_new_one() {
    let (settings, kept) = auto_settings();
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept
    };
    let (mut core, now) = core_with_members((settings, kept));
    core.handle(bot_has_role_sync_permissions(), now);
    let profile = || fetched(Fetch::Player(POLARBLUNK), &named(Some("kwis.")));
    core.handle(profile(), now);
    left(&mut core, now);
    core.handle(manager_on(OTHER_SERVER, "t2"), now);
    let late = found_on(Some(SERVER), "kwis.", Some(9));
    assert_eq!(core.handle(late, now), []);
    // The next member list.
    let later = now + Duration::from_secs(6 * 3600);
    core.handle(Event::Tick, later);
    assert_eq!(
        members(&mut core, later),
        [Action::Fetch(Fetch::Player(STEVE))]
    );
    assert_eq!(
        core.handle(fetched(Fetch::Player(STEVE), &named(None)), later),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(profile(), later),
        [Action::FindMember {
            server: Some(OTHER_SERVER),
            username: "kwis.".into(),
        }]
    );
}

// 301 linked players, of whom 45 wait in the core for room in the role sync queue.
#[test]
fn waiting_role_jobs_go_nowhere_after_the_removal_and_take_no_place() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    core.handle(
        super::panel::member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert_eq!(role_jobs(read_members(&mut core, now)).len(), 256);
    left(&mut core, now);
    assert_eq!(released(&mut core, 256, now), []);
    let back = role_jobs(core.handle(bot_has_role_sync_permissions(), now));
    assert_eq!(back.len(), 1, "the first sync of the run: {back:?}");
}

// The answer to the sync in flight never comes, so the next run must not wait for it.
#[test]
fn a_running_sync_run_ends_at_the_removal_and_starts_over_at_the_return() {
    let (settings, kept) = pinned();
    let kept = Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let run = role_jobs(core.handle(bot_has_role_sync_permissions(), now));
    assert!(
        run.iter()
            .all(|job| matches!(job, Action::SyncRoles { .. })),
        "{run:?}"
    );
    read_members(&mut core, now);
    core.handle(super::roles::manage_roles(false), now);
    assert_eq!(
        role_jobs(core.handle(bot_has_role_sync_permissions(), now)).len(),
        1
    );
    let removed = left(&mut core, now);
    none_of(&removed);
    assert!(
        format!("{removed:?}").contains("2 members not reached keep their old roles"),
        "{removed:?}"
    );
    let first = role_jobs(core.handle(bot_has_role_sync_permissions(), now));
    let [Action::SyncRoles { member, .. }] = first.as_slice() else {
        panic!("{first:?}");
    };
    let synced = Event::MemberSynced {
        member: *member,
        outcome: SyncOutcome::Done,
    };
    assert_eq!(role_jobs(core.handle(synced, now)).len(), 1);
}

// Steve's head is on its way, so the card of his join waits in the core.
#[test]
fn a_post_that_waits_for_a_head_goes_nowhere_after_the_removal() {
    for (removed, posts) in [(false, true), (true, false)] {
        let (mut core, now) = core_with_bot_access(pinned());
        core.handle(Event::HeadEmojis(Some(Vec::new())), now);
        let waits = core.handle(line("[VIP] Steve joined the guild!"), now);
        assert!(
            !(waits.iter())
                .any(|action| matches!(action, Action::PostCard { .. } | Action::Post { .. })),
            "{waits:?}"
        );
        if removed {
            left(&mut core, now);
        }
        let late = core.handle(Event::Tick, now + Duration::from_secs(5));
        assert_eq!(!requests(&late).is_empty(), posts, "{late:?}");
    }
}

// The guild info was asked for before the removal, and it shows a free slot.
#[test]
fn a_free_slot_waits_for_the_return() {
    let (settings, kept) = super::offers::queued(&[8, 9]);
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(super::waitlist::sign_up_access(true), now);
    feed_online_list(&mut core, now);
    left(&mut core, now);
    let read = super::offers::feed(&mut core, super::offers::info("Members: 124/125"), now);
    none_of(&read);
    assert!(
        !(read.iter()).any(|action| matches!(action, Action::Save(Part::Waitlist(_)))),
        "{read:?}"
    );
}

// An alert still reaches the log.
#[test]
fn an_alert_goes_to_the_log_only_while_the_server_is_left() {
    let (mut core, now) = pinned_core();
    left(&mut core, now);
    let actions = core.handle(Event::Problem("no route".into()), now);
    assert!(
        matches!(actions.as_slice(), [Action::Alert { channel: None, .. }]),
        "{actions:?}"
    );
}

const NICKNAMES_FAILED: &str = "Discord didn't send the members' nicknames. Go back and try again.";
const MEMBERS_FAILED: &str = "Discord didn't send the server members. Open the page again.";

// With a variable's server, the panels stay open at the removal. The controls open the page
// that waits for a read.
fn waiting_page(core: &mut Core, controls: &[&str], now: Instant) -> Vec<Action> {
    let mut actions = Vec::new();
    for control in controls {
        actions = core.handle(super::panel::panel_press(control, &[], "b1"), now);
    }
    actions
}

const READING_PAGES: [(&[&str], &str); 2] = [
    (
        &["area:nicknames", "toggle:discord.sync_nicknames"],
        NICKNAMES_FAILED,
    ),
    (&["area:link_members"], MEMBERS_FAILED),
];

fn core_with_a_variables_server() -> (Core, Instant) {
    let (settings, kept) = pinned();
    let settings = settings
        .with_sync_nicknames(false)
        .with_server(Some(SERVER));
    let (mut core, now) = core_with_bot_access((settings, kept));
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    (core, now)
}

#[test]
fn a_page_that_waits_for_a_read_at_the_removal_gets_no_edit() {
    for (controls, _) in READING_PAGES {
        let (mut core, now) = core_with_a_variables_server();
        let opened = waiting_page(&mut core, controls, now);
        let shown = super::panel::text(super::panel::panel_of(&opened));
        assert!(shown.contains("-# Reading the "), "{shown}");
        none_of(&left(&mut core, now));
    }
}

#[test]
fn a_page_opened_after_the_removal_waits_for_no_read() {
    for (controls, failed) in READING_PAGES {
        let (mut core, now) = core_with_a_variables_server();
        left(&mut core, now);
        let opened = waiting_page(&mut core, controls, now);
        none_of(&opened);
        let shown = super::panel::text(super::panel::panel_of(&opened));
        assert!(shown.contains(failed), "{shown}");
    }
}
