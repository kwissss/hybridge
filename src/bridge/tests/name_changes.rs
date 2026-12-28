use super::auto_links::{MOJANG_STEVE, link};
use super::members_page::officer_opens;
use super::members_page::{feed, list_of, listed};
use super::panel::{member_press, panel_of, text};
use super::player_directory::MOJANG_BOB;
use super::*;

const MEMBER: u64 = 7;

// The format of the captured /g members output, with Steve added as a member.
const MEMBERS: [&str; 11] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "                             -- Member --",
    "[VIP] Steve ●  ",
    "Total Members: 2",
    "Online Members: 1",
    "-----------------------------------------------------",
];

fn member() -> NonZeroU64 {
    NonZeroU64::new(MEMBER).unwrap()
}

// Steve was OldSteve when the bridge last saw him.
fn name_changed_settings(linked: bool) -> (Settings, Kept) {
    (
        settings().with_sync_nicknames(true),
        Kept {
            links: if linked {
                vec![Link {
                    uuid: STEVE,
                    ..link(MEMBER, "OldSteve")
                }]
            } else {
                Vec::new()
            },
            ..seen_members(&[(STEVE, "OldSteve", 1_690_000_000)])
        },
    )
}

fn name_change_notice() -> Action {
    card_to(
        OFFICER_CHANNEL,
        notification("OldSteve is now Steve", YELLOW),
    )
}

fn new_nickname() -> Action {
    Action::SyncRoles(MemberSync {
        server: Some(SERVER),
        member: member(),
        add: Vec::new(),
        remove: Vec::new(),
        nickname: Some("Steve".into()),
        roles_keeping_name: Vec::new(),
        in_run: false,
        reason: "Steve is Member in the guild".into(),
    })
}

fn saves_links(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::Save(Part::Links(_))))
}

// The login's member list lacks OldSteve, so Mojang names the UUID of the unknown Steve.
fn list_then_mojang(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let listed: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert!(
        listed.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{listed:?}"
    );
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    )
}

fn officer_posts(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| {
            matches!(action, Action::PostCard { channel, .. } if *channel == OFFICER_CHANNEL)
        })
        .collect()
}

#[test]
fn a_linked_members_name_change_tells_the_officers_and_keeps_the_link() {
    let (mut core, now) = core_with_bot_access(name_changed_settings(true));
    let actions = list_then_mojang(&mut core, now);
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(actions.contains(&new_nickname()), "{actions:?}");
    // A later sighting under the new name is no new name change.
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
}

#[test]
fn a_name_change_seen_in_chat_tells_the_officers() {
    let (mut core, now) = ready_core_with(name_changed_settings(true));
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
}

#[test]
fn an_unlinked_members_name_change_has_no_notice() {
    let (mut core, now) = connected_core_with(name_changed_settings(false));
    let actions = list_then_mojang(&mut core, now);
    assert!(
        actions.iter().any(
            |action| matches!(action, Action::Save(Part::PlayerNames(names)) if names.written[0].name == "Steve")
        ),
        "{actions:?}"
    );
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::Save(Part::Links(_)) | Action::SyncRoles { .. }
        )),
        "{actions:?}"
    );
}

#[test]
fn without_an_officer_channel_the_nickname_still_changes() {
    let (mut core, now) = core_with_bot_access({
        let (settings, kept) = name_changed_settings(true);
        (settings.with_officer_channel(None), kept)
    });
    let actions = list_then_mojang(&mut core, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::PostCard { .. })),
        "{actions:?}"
    );
    assert!(actions.contains(&new_nickname()), "{actions:?}");
}

// Another member's link to the old owner of the name Steve stays, and so does its role sync.
#[test]
fn a_name_change_replaces_no_other_link() {
    let other = Link {
        uuid: player_uuid("01d5be0e01d5be0e01d5be0e01d5be0e"),
        ..link(8, "Steve")
    };
    let (mut core, now) = ready_core_with({
        let (settings, kept) = name_changed_settings(false);
        (
            settings,
            Kept {
                links: vec![
                    Link {
                        uuid: STEVE,
                        ..link(MEMBER, "OldSteve")
                    },
                    other.clone(),
                ],
                ..kept
            },
        )
    });
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles(sync) if sync.member.get() == 8)),
        "{actions:?}"
    );
    // Steve's link is still the one member 7 made, and member 8 keeps theirs.
    let unlink = core.handle(line("Guild > [VIP] Steve [Member]: !unlink"), now);
    let saved = unlink.iter().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links.clone()),
        _ => None,
    });
    assert_eq!(saved, Some(vec![other]), "{unlink:?}");
}

// A ban holds only the UUID, so the new name shows on the Bans page and the member card without
// a rewrite of the ban.
#[test]
fn a_renamed_players_ban_shows_the_new_name() {
    let (settings, kept) = name_changed_settings(true);
    let (mut core, now) = connected_core_with((
        settings,
        Kept {
            bans: vec![super::bans::ban("griefing", None)],
            ..kept
        },
    ));
    let actions = list_then_mojang(&mut core, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Bans(_)))),
        "{actions:?}"
    );
    core.handle(Event::Connected(Side::Discord), now);
    let page = core.handle(
        member_press("open:bans", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&page));
    assert!(shown.contains("**Steve** · no end"), "{shown}");
    assert!(!shown.contains("OldSteve"), "{shown}");
    officer_opens(&mut core, now);
    let picked = core.handle(
        member_press(
            "cfg:900:members:card",
            &[STEVE.as_str()],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    );
    let shown = text(panel_of(&picked));
    assert!(shown.starts_with("## Steve\n"), "{shown}");
    assert!(shown.contains("\n🚫 **Banned**"), "{shown}");
}

const GUILD_MEMBER: NonZeroU64 = NonZeroU64::new(900).unwrap();
const MEMBER_RANK: NonZeroU64 = NonZeroU64::new(901).unwrap();

fn synced_roles(settings: Settings) -> Settings {
    settings
        .with_guild_member_roles(vec![GUILD_MEMBER])
        .with_rank_roles(vec![("Member".into(), MEMBER_RANK)])
}

fn role_syncs(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect()
}

fn removes_a_role(action: &Action) -> bool {
    matches!(action, Action::SyncRoles(MemberSync { remove, .. }) if !remove.is_empty())
}

fn core_with_synced_roles() -> (Core, Instant) {
    let (settings, kept) = name_changed_settings(true);
    core_with_bot_access((synced_roles(settings), kept))
}

fn steve_is_member() -> Action {
    Action::SyncRoles(MemberSync {
        server: Some(SERVER),
        member: member(),
        add: vec![GUILD_MEMBER, MEMBER_RANK],
        remove: Vec::new(),
        nickname: Some("Steve".into()),
        roles_keeping_name: Vec::new(),
        in_run: false,
        reason: "Steve is Member in the guild".into(),
    })
}

fn mojang_names_steve() -> Event {
    fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE)
}

#[test]
fn a_linked_members_name_change_syncs_the_roles_once_and_removes_none() {
    let (mut core, now) = core_with_synced_roles();
    let mut listed = core.handle(account_login("TIDEWATERRRRRRRR"), now);
    listed.extend(feed(&mut core, MEMBERS.map(line).into(), now));
    assert!(!listed.iter().any(removes_a_role), "{listed:?}");
    let answered = core.handle(mojang_names_steve(), now);
    assert_eq!(role_syncs(&answered), [&steve_is_member()]);
}

// Mojang gives no player to a name with a dash, so its lookup ends at once.
#[test]
fn a_listed_name_that_mojang_cannot_have_ends_no_wait_for_the_other_names() {
    let (mut core, now) = core_with_synced_roles();
    let mut listed = core.handle(account_login("TIDEWATERRRRRRRR"), now);
    listed.extend(feed(&mut core, members_named(&["a-b", "Steve"]), now));
    assert!(!listed.iter().any(removes_a_role), "{listed:?}");
    let answered = core.handle(mojang_names_steve(), now);
    assert_eq!(role_syncs(&answered), [&steve_is_member()]);
}

// The bridge account, and these names with the rank Member.
fn members_named(names: &[&str]) -> Vec<Event> {
    let mut rows = vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
    ];
    rows.extend(
        names
            .iter()
            .map(|name| listed(&format!("{name} ●  "), &[true])),
    );
    list_of(rows)
}

fn mojang_names_bob() -> Event {
    fetched(Fetch::UuidOfName("bob".into()), MOJANG_BOB)
}

fn mojang_fails(name: &str) -> Event {
    fetched_with_limit(Fetch::UuidOfName(name.into()), 500, "", None)
}

enum Step {
    // The answer to the read of the member list, with these names.
    List(&'static [&'static str]),
    // The bridge account connects again, until the read of the member list goes out.
    Reconnect,
    On(Event),
}

fn reconnect(core: &mut Core, now: &mut Instant) -> Vec<Action> {
    let read = Action::SendInGame("g members".into());
    let mut actions = core.handle(Event::Disconnected(Side::Minecraft), *now);
    // By then, the other reads in flight have run out, so none of them takes the list.
    *now += Duration::from_secs(10);
    actions.extend(core.handle(Event::Tick, *now));
    actions.extend(core.handle(Event::Connected(Side::Minecraft), *now));
    for _ in 0..30 {
        if actions.contains(&read) {
            break;
        }
        *now += Duration::from_secs(1);
        actions.extend(core.handle(Event::Tick, *now));
    }
    assert!(actions.contains(&read), "{actions:?}");
    actions
}

// No list shows the name OldSteve, and the last step of each case ends the wait for the names
// that it shows.
#[test]
fn a_linked_member_who_left_loses_the_roles_however_the_wait_for_a_listed_name_ends() {
    use Step::{List, On, Reconnect};
    let cases = [
        (
            "Mojang knows no player with the name",
            "OldSteve",
            vec![List(&["Bob"]), On(no_player("bob"))],
        ),
        (
            "the name is another player's",
            "OldSteve",
            vec![List(&["Bob"]), On(mojang_names_bob())],
        ),
        (
            "the lookup fails, and the next list asks again",
            "OldSteve",
            vec![
                List(&["Bob"]),
                On(mojang_fails("bob")),
                Reconnect,
                List(&["Bob"]),
                On(mojang_names_bob()),
            ],
        ),
        (
            "the bridge account disconnects",
            "OldSteve",
            vec![
                List(&["Bob"]),
                On(Event::Disconnected(Side::Minecraft)),
                On(mojang_names_bob()),
            ],
        ),
        (
            "a new list comes with the same name",
            "OldSteve",
            vec![
                List(&["Bob"]),
                Reconnect,
                List(&["Bob"]),
                On(mojang_names_bob()),
            ],
        ),
        (
            "a new list comes without the name",
            "OldSteve",
            vec![List(&["Bob"]), Reconnect, List(&[]), On(mojang_names_bob())],
        ),
        (
            "the new name leaves the list",
            "Steve",
            vec![
                List(&["Steve"]),
                Reconnect,
                List(&[]),
                On(mojang_names_steve()),
            ],
        ),
        (
            "the new name leaves the guild",
            "Steve",
            vec![
                List(&["Steve"]),
                On(line("[VIP] Steve left the guild!")),
                On(mojang_names_steve()),
            ],
        ),
    ];
    for (case, name, steps) in cases {
        let (mut core, mut now) = core_with_synced_roles();
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        let mut ended = Vec::new();
        for step in steps {
            assert!(!ended.iter().any(removes_a_role), "{case}: {ended:?}");
            ended = match step {
                List(names) => {
                    let listed = feed(&mut core, members_named(names), now);
                    // The link syncs with each list that counts.
                    assert!(!role_syncs(&listed).is_empty(), "{case}: {listed:?}");
                    core.handle(Event::RoleJobDone, now);
                    listed
                }
                Reconnect => reconnect(&mut core, &mut now),
                On(event) => core.handle(event, now),
            };
        }
        let removal = Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: member(),
            add: Vec::new(),
            remove: vec![GUILD_MEMBER, MEMBER_RANK],
            nickname: Some(name.into()),
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: format!("{name} isn't in the guild"),
        });
        assert_eq!(role_syncs(&ended).last(), Some(&&removal), "{case}");
    }
}
