// Answers from a Discord server that the bridge moved away from, while the bot is on both servers,
// or that the bridge no longer knows as its own.
use super::discord_servers::manager_on;
use super::link_members::{
    admin_opens, each_source, guild_core, guild_list, pick_everyone, server_member,
};
use super::members_page::feed;
use super::panel::{PANEL, member_press, panel_press, text};
use super::player_links::{directory_knows, found_on, link};
use super::role_answers::{added, fails};
use super::role_queue::role_jobs;
use super::roles::{
    JOIN, list_again, manage_roles, read_members, role, second_read_sent, synced_settings,
};
use super::*;

fn full_access(server: NonZeroU64) -> Event {
    access_on(
        server,
        BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 20,
            ..BotAccess::default()
        },
    )
}

fn on_new_server(control: &str, values: &[&str]) -> Event {
    let control = format!("cfg:{PANEL}:{control}");
    match member_press(&control, values, &[], true, "b1") {
        Event::Press(press) => Event::Press(Press {
            server: Some(OTHER_SERVER),
            ..press
        }),
        event => event,
    }
}

pub(super) fn leaves_old_server(core: &mut Core, now: Instant) {
    let overview = member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(overview, now);
    core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    core.handle(panel_press("move:server", &[], "b2"), now);
    let left = core.handle(panel_press("confirm_move:server", &[], "b3"), now);
    let unpinned = Action::Save(Part::BridgeServer(None));
    assert!(left.contains(&unpinned), "{left:?}");
}

pub(super) fn starts_on_new_server(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(full_access(OTHER_SERVER), now);
    let opened = core.handle(manager_on(OTHER_SERVER, "t2"), now);
    let pinned = Action::Save(Part::BridgeServer(Some(OTHER_SERVER)));
    assert!(opened.contains(&pinned), "{opened:?}");
    opened
}

fn moves(core: &mut Core, now: Instant) {
    leaves_old_server(core, now);
    starts_on_new_server(core, now);
}

fn shown(actions: &[Action]) -> String {
    (actions.iter())
        .find_map(|action| match action {
            Action::EditPanel { panel, .. }
            | Action::PanelRespond {
                response: PanelResponse::Update(panel) | PanelResponse::Open(panel),
                ..
            } => Some(text(panel)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no panel: {actions:?}"))
}

fn on_old_server((settings, mut kept): (Settings, Kept)) -> (Core, Instant) {
    kept.bridge_server = Some(SERVER);
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(full_access(SERVER), now);
    (core, now)
}

#[test]
fn late_nicknames_leave_the_preview_to_the_new_server() {
    let nicknames = |server, name: &str| Event::Nicknames {
        server: Some(server),
        read: NicknameRead::Members(vec![NamedMember {
            member: role(7),
            name: name.into(),
            roles: Vec::new(),
        }]),
    };
    let reads = |actions: &[Action], of| {
        (actions.iter()).any(
            |action| matches!(action, Action::ReadNicknames { server, .. } if *server == Some(of)),
        )
    };
    let kept = Kept {
        links: vec![link(7, "Steve")],
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    };
    let (mut core, now) = on_old_server((settings(), kept));
    let overview = member_press("open:overview", &[], &[ADMIN_ROLE], false, "t0");
    core.handle(overview, now);
    core.handle(panel_press("area:nicknames", &[], "b0"), now);
    let toggle = "toggle:discord.sync_nicknames";
    let read = core.handle(panel_press(toggle, &[], "b1"), now);
    assert!(reads(&read, SERVER), "{read:?}");
    moves(&mut core, now);
    core.handle(on_new_server("area:nicknames", &[]), now);
    let read = core.handle(on_new_server(toggle, &[]), now);
    assert!(reads(&read, OTHER_SERVER), "{read:?}");
    assert_eq!(core.handle(nicknames(SERVER, "oldname"), now), []);
    let page = shown(&core.handle(nicknames(OTHER_SERVER, "newname"), now));
    assert!(page.contains("newname → Steve"), "{page}");
}

#[test]
fn late_server_members_leave_link_members_to_the_new_server() {
    let members = |server, member| Event::ServerMembers {
        server: Some(server),
        read: ServerMemberRead::Members(vec![server_member(member, "mossy", Some("Mossy"), None)]),
    };
    let reads = |server| Action::ReadServerMembers {
        server: Some(server),
    };
    let guild = each_source();
    let known: Vec<&str> = (guild.players.iter().copied()).chain(["OldFern"]).collect();
    let kept = Kept {
        player_names: directory_knows(&known),
        ..Kept::default()
    };
    let (mut core, now) = on_old_server((settings(), kept));
    feed(&mut core, guild_list(guild.players), now);
    let open = member_press("open:link_members", &[], &[ADMIN_ROLE], false, "t0");
    let read = core.handle(open, now);
    assert!(read.contains(&reads(SERVER)), "{read:?}");
    moves(&mut core, now);
    let read = core.handle(on_new_server("area:link_members", &[]), now);
    assert!(read.contains(&reads(OTHER_SERVER)), "{read:?}");
    assert_eq!(core.handle(members(SERVER, 601), now), []);
    let page = shown(&core.handle(members(OTHER_SERVER, 602), now));
    assert!(page.contains("<@602>"), "{page}");
    assert!(!page.contains("<@601>"), "{page}");
}

// Link members searches for the same name on both servers, so only the server tells the answers
// apart.
#[test]
fn a_late_name_search_leaves_link_members_to_the_new_server() {
    let found = |server, member| Event::MembersSearched {
        server: Some(server),
        name: "wren".into(),
        search: NameSearch::Members(vec![server_member(member, "wren", None, None)]),
    };
    let large = |server| Event::ServerMembers {
        server: Some(server),
        read: ServerMemberRead::Large,
    };
    let search = |server| Action::SearchMembers {
        server: Some(server),
        name: "wren".into(),
    };
    let kept = Kept {
        player_names: directory_knows(&["Wren"]),
        ..Kept::default()
    };
    let (mut core, now) = on_old_server((settings(), kept));
    feed(&mut core, guild_list(&["Wren"]), now);
    let open = member_press("open:link_members", &[], &[ADMIN_ROLE], false, "t0");
    core.handle(open, now);
    let sent = core.handle(large(SERVER), now);
    assert!(sent.contains(&search(SERVER)), "{sent:?}");
    moves(&mut core, now);
    core.handle(on_new_server("area:link_members", &[]), now);
    let sent = core.handle(large(OTHER_SERVER), now);
    assert!(sent.contains(&search(OTHER_SERVER)), "{sent:?}");
    assert_eq!(core.handle(found(SERVER, 601), now), []);
    core.handle(found(OTHER_SERVER, 602), now);
    let page = shown(&core.handle(on_new_server("link_members:list", &[]), now));
    assert!(page.contains("Wren → <@602> · name match"), "{page}");
    assert!(!page.contains("<@601>"), "{page}");
}

// The answer can also come before the first /config on the new server.
#[test]
fn a_late_refused_rename_does_not_stop_the_rename_on_the_new_server() {
    let joins = |server| Event::JoinedServer {
        server,
        member: role(7),
        username: "steve".into(),
        bot: false,
    };
    for before_config in [false, true] {
        let (mut core, now) = on_old_server(synced_settings());
        let sent = role_jobs(core.handle(joins(SERVER), now));
        assert_eq!(sent.len(), 1, "{sent:?}");
        let refused = super::renamed(role(7), false, NicknameResult::Refused);
        leaves_old_server(&mut core, now);
        if before_config {
            assert_eq!(core.handle(refused, now), []);
            starts_on_new_server(&mut core, now);
        } else {
            starts_on_new_server(&mut core, now);
            assert_eq!(core.handle(refused, now), []);
        }
        core.handle(Event::RoleJobDone, now);
        let sent = role_jobs(core.handle(joins(OTHER_SERVER), now));
        assert!(
            matches!(
                &sent[..],
                [Action::SyncRoles(MemberSync { nickname: Some(name), .. })]
                    if name == "Steve"
            ),
            "before /config: {before_config}, {sent:?}"
        );
    }
}

// A sync of Steve on the old server that has no answer yet, and the one of the sync run that a
// join role starts on the new server.
fn two_syncs() -> (Core, Instant, Action, Action) {
    let (mut core, now) = on_old_server(synced_settings());
    let mut old = role_jobs(read_members(&mut core, now));
    assert_eq!(old.len(), 1, "{old:?}");
    moves(&mut core, now);
    let set = on_new_server("set:discord.join_roles", &[&JOIN.to_string()]);
    let mut new = role_jobs(core.handle(set, now));
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(added(&new, JOIN), "{new:?}");
    (core, now, old.remove(0), new.remove(0))
}

#[test]
fn the_role_sync_queue_still_knows_the_later_sync_after_a_late_answer() {
    let (mut core, now, old, new) = two_syncs();
    assert_eq!(core.handle(confirmed(&old), now), []);
    let demoted = line("[VIP] Steve was demoted from Officer to Member");
    let next = role_jobs(core.handle(demoted, now));
    assert_eq!(next.len(), 1, "{next:?}");
    assert!(!added(&next, JOIN), "on its way: {next:?}");
    core.handle(fails(&new, JOIN), now);
    let promoted = line("[VIP] Steve was promoted from Member to Officer");
    let next = role_jobs(core.handle(promoted, now));
    assert!(added(&next, JOIN), "failed: {next:?}");
}

#[test]
fn a_late_answer_counts_in_no_sync_run_of_the_new_server() {
    let (mut core, now, old, new) = two_syncs();
    assert_eq!(core.handle(confirmed(&super::in_run(old)), now), []);
    let page = shown(&core.handle(on_new_server("area:roles", &[]), now));
    assert!(page.contains("Syncing roles… 0 of 1 done."), "{page}");
    core.handle(confirmed(&new), now);
    let page = shown(&core.handle(on_new_server("area:roles", &[]), now));
    assert!(!page.contains("Syncing roles… 0 of 1 done."), "{page}");
}

// The second full sync waits in the core, because the read of the first one has not ended.
#[test]
fn a_role_job_that_waits_before_a_move_never_goes_to_the_new_server() {
    for moved in [false, true] {
        let (mut core, now) = on_old_server(synced_settings());
        assert_eq!(role_jobs(read_members(&mut core, now)).len(), 1);
        let now = second_read_sent(&mut core, now);
        assert_eq!(role_jobs(list_again(&mut core, now)), []);
        if moved {
            moves(&mut core, now);
        }
        let later: Vec<Action> = (0..10)
            .flat_map(|_| core.handle(Event::RoleJobDone, now))
            .filter(|action| {
                matches!(
                    action,
                    Action::ReadLinkedMembers { .. } | Action::SyncRoles(_)
                )
            })
            .collect();
        // Control: without the move, the read and the sync go.
        assert_eq!(later.len(), if moved { 0 } else { 2 }, "{later:?}");
    }
}

// The guild channel comes from a variable, and no server is saved, so the bridge knows no server
// once the channel is deleted.
fn guild_channel_deleted(core: &mut Core, now: Instant) {
    let access = BotAccess {
        channels: [(OFFICER_CHANNEL, true)].into(),
        manage_roles: true,
        manage_nicknames: true,
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, access), now);
}

#[test]
fn the_searches_of_link_members_go_on_when_the_guild_channel_is_deleted_during_a_search() {
    let guild = each_source();
    let (mut core, now) = guild_core(&guild);
    admin_opens(&mut core, now);
    pick_everyone(&mut core, &guild, now);
    let search = |username: &str| Action::FindMember {
        server: Some(SERVER),
        username: username.into(),
    };
    let no_intent = Event::ServerMembers {
        server: Some(SERVER),
        read: ServerMemberRead::NoIntent,
    };
    let first = core.handle(no_intent, now);
    assert!(first.contains(&search("lantern.moth")), "{first:?}");
    guild_channel_deleted(&mut core, now);
    let next = core.handle(found_on(Some(SERVER), "lantern.moth", Some(101)), now);
    assert!(
        (next.iter()).any(|action| matches!(
            action,
            Action::FindMember { username, .. } if username == "quillwrites"
        )),
        "{next:?}"
    );
    let page = text(&super::link_members::shown(&mut core, "list", &[], now));
    assert!(
        page.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{page}"
    );
}

#[test]
fn a_sync_run_goes_on_when_the_guild_channel_is_deleted_during_a_sync() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    let first = role_jobs(core.handle(bot_has_role_sync_permissions(), now));
    let [first] = &first[..] else {
        panic!("{first:?}");
    };
    guild_channel_deleted(&mut core, now);
    let second = role_jobs(core.handle(confirmed(first), now));
    let [second @ Action::SyncRoles(sync)] = &second[..] else {
        panic!("{second:?}");
    };
    assert_eq!(sync.member, role(8));
    let ended = core.handle(confirmed(second), now);
    assert!(
        format!("{ended:?}").contains("Synced the roles of 2 members."),
        "{ended:?}"
    );
}
