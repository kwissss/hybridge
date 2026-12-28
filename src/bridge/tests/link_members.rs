use super::auto_links::{directory_knows, id, link, named, uuid_for};
use super::members_page::{feed, list_of, listed};
use super::panel::{member_press, panel_of, panel_press, rows, text};
use super::*;

const VERIFIED: u64 = 31;
// A role that the Permissions page gave /forcelink.
pub(super) const LINKER_ROLE: u64 = 52;

pub(super) fn server_member(
    member: u64,
    username: &str,
    display_name: Option<&str>,
    nickname: Option<&str>,
) -> ServerMember {
    ServerMember {
        discord: id(member),
        username: username.into(),
        display_name: display_name.map(String::from),
        nickname: nickname.map(String::from),
        avatar: format!(
            "https://cdn.discordapp.com/embed/avatars/{}.png",
            member % 6
        ),
    }
}

// A guild of these unlinked players and OldFern, who is outside the guild and linked to
// fernglade, and the Discord server's members.
pub(super) struct Guild<'a> {
    pub players: &'a [&'a str],
    // The Discord name on each player's Hypixel profile.
    pub profiles: &'a [(&'a str, &'a str)],
    pub server: Vec<ServerMember>,
    pub roles: Vec<RolePermissions>,
}

pub(super) fn guild_list(players: &[&str]) -> Vec<Event> {
    let row: String = players
        .iter()
        .map(|player| format!("{player} ●  "))
        .collect();
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed(&row, &vec![false; players.len()]),
    ])
}

// The core with the member list read, before anyone opens the page.
pub(super) fn guild_core(guild: &Guild) -> (Core, Instant) {
    let mut known = guild.players.to_vec();
    known.push("OldFern");
    let (mut core, now) = unlisted_core(guild, &known);
    feed(&mut core, guild_list(guild.players), now);
    (core, now)
}

// The core before the member list came, with the names that the player directory knows.
fn unlisted_core(guild: &Guild, known: &[&str]) -> (Core, Instant) {
    let (mut core, now) = connected_core_with((
        settings().with_verified_role(Some(id(VERIFIED))),
        Kept {
            links: vec![link(109, "OldFern")],
            player_names: directory_knows(known),
            role_permissions: guild.roles.clone(),
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    (core, now)
}

// Hypixel answers each read of a profile, which starts the next one.
pub(super) fn answer_profiles(
    core: &mut Core,
    mut actions: Vec<Action>,
    guild: &Guild,
    now: Instant,
) {
    while let Some(uuid) = actions.iter().find_map(|action| match action {
        Action::Fetch(Fetch::Player(uuid)) => Some(*uuid),
        _ => None,
    }) {
        let profile = guild
            .profiles
            .iter()
            .find(|(player, _)| uuid_for(player) == uuid);
        let body = named(profile.map(|(_, discord)| *discord));
        actions = core.handle(fetched(Fetch::Player(uuid), &body), now);
    }
}

pub(super) fn admin_opens(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        member_press("open:link_members", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    )
}

// The page open for an admin, after Discord listed the server members and Hypixel answered
// each profile.
pub(super) fn page_core(guild: &Guild) -> (Core, Instant) {
    let (mut core, now) = guild_core(guild);
    let opened = admin_opens(&mut core, now);
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    answer_profiles(&mut core, opened, guild, now);
    (core, now)
}

pub(super) fn press(core: &mut Core, action: &str, values: &[&str], now: Instant) -> Vec<Action> {
    core.handle(
        panel_press(&format!("link_members:{action}"), values, "b1"),
        now,
    )
}

pub(super) fn shown(core: &mut Core, action: &str, values: &[&str], now: Instant) -> Panel {
    panel_of(&press(core, action, values, now)).clone()
}

pub(super) const INTRO: &str = "## Link members\n\
    Link guild members to their Discord accounts. A suggestion comes from the Discord name on \
    the player's Hypixel profile, or from a server member with the same name.";

// One player for each source, a near miss, and a player whose match is linked to OldFern.
pub(super) fn each_source() -> Guild<'static> {
    Guild {
        players: &[
            "Lanternmoth",
            "Quill",
            "Pebble_Miner",
            "Mossy",
            "Fern_Glade",
        ],
        profiles: &[
            ("Lanternmoth", "Lantern.Moth#0420"),
            ("Quill", "QuillWrites"),
        ],
        server: vec![
            server_member(101, "lantern.moth", None, None),
            server_member(102, "quill_new", Some("QuillWrites"), None),
            server_member(103, "pebble.miner", None, None),
            server_member(104, "harbor_light", None, Some("Sir Mossy (EU)")),
            server_member(105, "rockgarden", None, Some("Mossyrock")),
            server_member(109, "fernglade", None, None),
        ],
        roles: Vec::new(),
    }
}

#[test]
fn the_page_suggests_a_member_from_each_source_and_never_a_linked_one() {
    let (mut core, now) = page_core(&each_source());
    let panel = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&panel),
        format!(
            "{INTRO}\n\
             **5 members aren't linked** · 4 suggestions\n\
             Fern\\_Glade · no suggestion\n\
             Lanternmoth → <@101> · Hypixel profile\n\
             Mossy → <@104> · name match\n\
             Pebble\\_Miner → <@103> · name match\n\
             Quill → <@102> · display name on Hypixel profile"
        )
    );
    assert_eq!(
        rows(&panel),
        [vec!["Review 5 members", "Link 1 suggested"], vec!["Back"]]
    );
}

#[test]
fn a_nickname_that_contains_the_name_is_suggested_only_when_it_is_the_one_match() {
    let (mut core, now) = page_core(&Guild {
        players: &["Mossy", "Quill"],
        profiles: &[],
        server: vec![
            server_member(104, "harbor_light", None, Some("Sir Mossy (EU)")),
            server_member(105, "rockgarden", None, Some("Quill | EU")),
            server_member(106, "inkwell", None, Some("Not Quill")),
        ],
        roles: Vec::new(),
    });
    let panel = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&panel),
        format!(
            "{INTRO}\n\
             **2 members aren't linked** · 1 suggestion\n\
             Mossy → <@104> · name match\n\
             Quill · no suggestion"
        )
    );
}

#[test]
fn a_stronger_match_of_another_member_hides_a_nickname_that_contains_the_name() {
    let (mut core, now) = page_core(&Guild {
        players: &["Bramble", "Lanternmoth", "Pebble_Miner", "Quill"],
        profiles: &[("Lanternmoth", "lantern.moth"), ("Quill", "QuillWrites")],
        server: vec![
            server_member(101, "bramble", None, None),
            server_member(102, "lantern.moth", None, None),
            server_member(103, "pebble.miner", None, None),
            server_member(104, "inkwell", Some("QuillWrites"), None),
            server_member(105, "harbor_light", None, Some("Sir Bramble (EU)")),
            server_member(106, "rockgarden", None, Some("Lanternmoth | EU")),
            server_member(107, "tidepool", None, Some("Not Pebble_Miner")),
            server_member(108, "driftwood", None, Some("Quill (EU)")),
        ],
        roles: Vec::new(),
    });
    let panel = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&panel),
        format!(
            "{INTRO}\n\
             **4 members aren't linked** · 4 suggestions\n\
             Bramble → <@101> · name match\n\
             Lanternmoth → <@102> · Hypixel profile\n\
             Pebble\\_Miner → <@103> · name match\n\
             Quill → <@104> · display name on Hypixel profile"
        )
    );
}

#[test]
fn a_conflict_shows_how_many_candidates_and_link_suggested_leaves_out_a_shared_proof() {
    let (mut core, now) = page_core(&Guild {
        players: &["Bramble", "Quill", "Wren"],
        profiles: &[("Wren", "wren.and.quill")],
        server: vec![
            server_member(106, "bramble", None, None),
            server_member(107, "brambleberry", Some("Bramble."), None),
            server_member(108, "wren.and.quill", None, Some("Quill and Wren")),
        ],
        roles: Vec::new(),
    });
    let panel = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&panel),
        format!(
            "{INTRO}\n\
             **3 members aren't linked** · 3 suggestions\n\
             Bramble · 2 candidates\n\
             Quill → <@108> · name match · also suggested for another member\n\
             Wren → <@108> · Hypixel profile · also suggested for another member"
        )
    );
    assert_eq!(rows(&panel)[0], ["Review 3 members", "Link 0 suggested"]);
}

#[test]
fn the_page_says_how_far_the_profile_reads_got_and_when_the_intent_is_missing() {
    let (mut core, now) = guild_core(&each_source());
    let opened = admin_opens(&mut core, now);
    assert!(
        opened.contains(&Action::ReadServerMembers {
            server: Some(SERVER)
        }),
        "{opened:?}"
    );
    let shown = text(panel_of(&opened));
    assert!(
        shown.contains("-# Reading the server members from Discord…"),
        "{shown}"
    );
    assert!(
        shown.contains("-# Reading Hypixel profiles… 0 of 5"),
        "{shown}"
    );
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::NoIntent,
        },
        now,
    );
    let first = uuid_for("Fern_Glade");
    core.handle(fetched(Fetch::Player(first), &named(None)), now);
    let shown = text(panel_of(&press(&mut core, "list", &[], now)));
    assert!(
        shown.contains(
            "> ⚠️ **Name matches are off** until the bot has the Server Members intent. Turn it on under Bot in the Discord Developer Portal."
        ),
        "{shown}"
    );
    assert!(
        shown.contains("-# Reading Hypixel profiles… 1 of 5"),
        "{shown}"
    );
}

#[test]
fn the_page_is_yellow_only_while_the_bot_lacks_the_server_members_intent() {
    let reads = [
        (ServerMemberRead::NoIntent, YELLOW),
        (ServerMemberRead::Members(each_source().server), BLURPLE),
        (ServerMemberRead::Failed, BLURPLE),
    ];
    for (read, color) in reads {
        let (mut core, now) = guild_core(&each_source());
        admin_opens(&mut core, now);
        core.handle(
            Event::ServerMembers {
                server: Some(SERVER),
                read: read.clone(),
            },
            now,
        );
        assert_eq!(
            shown(&mut core, "list", &[], now).color,
            color,
            "after {read:?}"
        );
    }
}

#[test]
fn link_suggested_shows_who_gets_linked_and_links_them_on_confirm() {
    let (mut core, now) = page_core(&each_source());
    let preview = shown(&mut core, "suggested", &[], now);
    assert_eq!(
        text(&preview),
        "## Link members\n\
         **1 member gets linked.** Their Hypixel profiles name these Discord accounts.\n\
         Lanternmoth → <@101>"
    );
    assert_eq!(rows(&preview), [vec!["Back", "Link 1 member"]]);
    let actions = press(&mut core, "confirm", &[], now);
    let lanternmoth = uuid_for("Lanternmoth");
    assert_eq!(
        actions[1..],
        [
            entry(
                "Link members",
                "<@101> is linked to Lanternmoth.",
                GREEN,
                Some(lanternmoth),
                &[("By", "<@7>")]
            ),
            Action::Save(Part::Links(vec![
                link(109, "OldFern"),
                link(101, "Lanternmoth")
            ])),
            Action::SyncRoles(MemberSync {
                server: Some(SERVER),
                member: id(101),
                add: vec![id(VERIFIED)],
                remove: Vec::new(),
                nickname: None,
                roles_keeping_name: Vec::new(),
                in_run: false,
                reason: "Lanternmoth is Member in the guild".into(),
            }),
            Action::LogPlayer(player_logs::linked(
                101,
                player_logs::named(lanternmoth, "Lanternmoth")
            )),
        ]
    );
    let summary = panel_of(&actions);
    assert_eq!(
        text(summary),
        "## Link members\n**Linked 1 member.**\n\
         -# 4 members are still not linked. Review again to pick their Discord accounts."
    );
    assert_eq!(rows(summary), [vec!["Back", "Review again"]]);
}

#[test]
fn back_on_the_preview_leads_to_the_list() {
    let (mut core, now) = page_core(&each_source());
    press(&mut core, "suggested", &[], now);
    let back = format!("cfg:{}:link_members:list", super::panel::PANEL);
    let preview = shown(&mut core, "suggested", &[], now);
    let Block::Buttons(buttons) = preview.blocks.last().unwrap() else {
        panic!("{preview:?}");
    };
    assert_eq!(buttons[0].id, back);
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(list.contains("**5 members aren't linked**"), "{list}");
}

const READING_LIST: &str = "-# Reading the guild member list…";

#[test]
fn a_page_opened_before_the_member_list_waits_for_it_and_then_reads_the_profiles() {
    let guild = each_source();
    let (mut core, now) = unlisted_core(&guild, &["Lanternmoth", "OldFern"]);
    let opened = text(panel_of(&admin_opens(&mut core, now)));
    assert!(opened.contains(READING_LIST), "{opened}");
    assert!(!opened.contains("is linked"), "{opened}");
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    let listed = feed(&mut core, guild_list(guild.players), now);
    answer_profiles(&mut core, listed, &guild, now);
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(
        list.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{list}"
    );
}

#[test]
fn names_that_come_after_the_page_opened_get_their_profiles_read() {
    let guild = Guild {
        players: &["Lanternmoth"],
        ..each_source()
    };
    let (mut core, now) = unlisted_core(&guild, &["OldFern"]);
    admin_opens(&mut core, now);
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    feed(&mut core, guild_list(guild.players), now);
    let waiting = text(&shown(&mut core, "list", &[], now));
    assert!(waiting.contains(READING_LIST), "{waiting}");
    assert!(!waiting.contains("is linked"), "{waiting}");
    let named = core.handle(super::auto_links::mojang("Lanternmoth"), now);
    answer_profiles(&mut core, named, &guild, now);
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(
        list.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{list}"
    );
    assert!(!list.contains(READING_LIST), "{list}");
}

#[test]
fn a_player_who_joins_while_the_page_is_open_gets_their_profile_read() {
    let guild = Guild {
        players: &["Quill"],
        ..each_source()
    };
    let (mut core, now) = unlisted_core(&guild, &["Quill", "Lanternmoth", "OldFern"]);
    feed(&mut core, guild_list(guild.players), now);
    let opened = admin_opens(&mut core, now);
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    answer_profiles(&mut core, opened, &guild, now);
    let joined = core.handle(line("[VIP] Lanternmoth joined the guild!"), now);
    assert!(
        joined.contains(&Action::Fetch(Fetch::Player(uuid_for("Lanternmoth")))),
        "{joined:?}"
    );
    answer_profiles(&mut core, joined, &guild, now);
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(
        list.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{list}"
    );
}
