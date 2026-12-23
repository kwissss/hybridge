use super::panel::{member_press, panel_of, panel_press, rows, text, values};
use super::role_queue::waiting_removals;
use super::setting_entries::audits;
use super::*;

#[test]
fn before_a_guild_channel_is_set_another_server_changes_nothing() {
    let mut core = core_from(
        settings()
            .with_guild_channel(None)
            .with_notification_channel(None),
    );
    let now = Instant::now();
    let officer_closed = BotAccess {
        channels: [(OFFICER_CHANNEL, false)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, officer_closed), now);
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let elsewhere = BotAccess {
        channels: [(OTHER_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(OTHER_SERVER, elsewhere), now);
    assert_eq!(
        relay(&mut core, line("Officer > [VIP] Steve [Officer]: hi")),
        []
    );
    let overview = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    let shown = text(panel_of(&overview));
    assert!(
        shown.contains(
            "↳ ⚠️ **The officer channel is off** until the bot can view and post in <#43>."
        ),
        "{shown}"
    );
}

pub(super) fn manager_on(server: NonZeroU64, token: &str) -> Event {
    match member_press("open:overview", &[], &[], true, token) {
        Event::SlashCommand(command) => Event::SlashCommand(SlashCommand {
            server: Some(server),
            ..command
        }),
        event => event,
    }
}

fn pins(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Save(Part::BridgeServer(_))))
        .collect()
}

fn panel_refusal(token: &str, text: &str) -> Vec<Action> {
    let id = if token.starts_with('t') { 900 } else { 901 };
    vec![Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(id).unwrap(),
            token: token.into(),
        },
        response: Response::PrivateCard(answer("Settings", text, RED)),
    }]
}

const OTHER_SERVER_TEXT: &str =
    "This bridge belongs to another Discord server. Change its settings there.";

#[test]
fn the_server_of_the_first_config_becomes_the_bridge_server() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    // A member without a staff role cannot open the panel, so their server stays out.
    let by_member = match manager_on(OTHER_SERVER, "t0") {
        Event::SlashCommand(command) => Event::SlashCommand(SlashCommand {
            manager: false,
            ..command
        }),
        event => event,
    };
    assert_eq!(
        without_saves(core.handle(by_member, now)),
        panel_refusal("t0", "Only officers can use this page.")
    );
    let first = core.handle(manager_on(SERVER, "t1"), now);
    assert_eq!(
        pins(&first),
        [&Action::Save(Part::BridgeServer(Some(SERVER)))]
    );
    assert_eq!(
        core.handle(manager_on(OTHER_SERVER, "t2"), now),
        panel_refusal("t2", OTHER_SERVER_TEXT)
    );
    let again = core.handle(manager_on(SERVER, "t3"), now);
    assert!(
        matches!(again.first(), Some(Action::PanelRespond { .. })),
        "{again:?}"
    );
    assert_eq!(pins(&again), Vec::<&Action>::new());
}

// A deleted guild channel is in no server, and the kept server still keeps the others out.
#[test]
fn the_kept_bridge_server_keeps_other_servers_out_without_a_guild_channel() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    };
    let mut core = core_from((settings().with_guild_channel(None), kept));
    let now = Instant::now();
    assert_eq!(
        without_saves(core.handle(manager_on(OTHER_SERVER, "t1"), now)),
        panel_refusal("t1", OTHER_SERVER_TEXT)
    );
    let opened = core.handle(manager_on(SERVER, "t2"), now);
    assert!(
        matches!(opened.first(), Some(Action::PanelRespond { .. })),
        "{opened:?}"
    );
    assert_eq!(pins(&opened), Vec::<&Action>::new());
}

#[test]
fn slash_commands_and_buttons_from_another_server_are_refused() {
    let (mut core, now) = ready_core_with(Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    });
    let refusal = |token: &str| {
        vec![Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(500).unwrap(),
                token: token.into(),
            },
            response: Response::PrivateCard(answer(
                "Not allowed",
                "This bridge belongs to another Discord server.",
                RED,
            )),
        }]
    };
    let on = |event: Event, server: Option<NonZeroU64>| match event {
        Event::SlashCommand(command) => Event::SlashCommand(SlashCommand { server, ..command }),
        event => event,
    };
    assert_eq!(
        core.handle(on(slash("status", 9, "t1"), Some(OTHER_SERVER)), now),
        refusal("t1")
    );
    let press = Event::Press(Press {
        interaction: discord_inputs::interaction("b1"),
        kind: PressKind::Control,
        control: "link-code".into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: NonZeroU64::new(9).unwrap(),
        name: "Alice".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(OTHER_SERVER),
    });
    assert_eq!(core.handle(press, now), refusal("b1"));
    // A DM has no server.
    for (user, server) in [(10, Some(SERVER)), (11, None)] {
        let actions = core.handle(on(slash("status", user, "t2"), server), now);
        let status = answer(
            "Status",
            &format!("Hypixel: connected\nDiscord: connected\nUptime: 3s\nVersion: {VERSION}"),
            GREEN,
        );
        assert_eq!(actions[0], reply("t2", status, false), "{server:?}");
    }
}

const SIGN_UP_CHANNEL: NonZeroU64 = NonZeroU64::new(46).unwrap();

// The stored settings that hold a channel or a role, which belong to one server.
const SERVER_SETTINGS: [&str; 12] = [
    "discord.guild_channel",
    "discord.officer_channel",
    "discord.log_channel",
    "guild_notifications.channel",
    "discord.officer_roles",
    "discord.admin_roles",
    "discord.verified_role",
    "discord.guild_member_roles",
    "discord.join_roles",
    "discord.rank_roles",
    "discord.nickname_exempt_roles",
    "joining.waitlist_channel",
];

// A bridge pinned to SERVER, with the officer channel from a variable, a sign-up message, role
// permissions, and a given join role.
fn pinned() -> (Settings, Kept) {
    let role = |id| NonZeroU64::new(id).unwrap();
    let settings = settings()
        .with_waitlist_channel(Some(SIGN_UP_CHANNEL))
        .with_verified_role(Some(role(31)))
        .with_join_roles(vec![role(32)])
        .with_sources(vec![(
            Key::OfficerChannel,
            Source::Env {
                var: "HYBRIDGE__DISCORD__OFFICER_CHANNEL".into(),
            },
        )]);
    let kept = Kept {
        bridge_server: Some(SERVER),
        role_permissions: vec![RolePermissions {
            role: role(OFFICER_ROLE),
            commands: vec!["kick".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
        given_join_roles: vec![(STEVE, role(32))],
        waitlist: WaitlistState {
            sign_up: Some(MessageRef {
                channel: SIGN_UP_CHANNEL,
                message: MESSAGE_ID,
            }),
            ..WaitlistState::default()
        },
        ..Kept::default()
    };
    (settings, kept)
}

fn pinned_core() -> Core {
    core_from(pinned())
}

#[test]
fn removal_from_the_bridge_server_keeps_its_settings_until_config_on_another_server() {
    let mut core = pinned_core();
    let now = Instant::now();
    core.handle(manager_on(SERVER, "t1"), now);
    let actions = core.handle(Event::RemovedFromServer(SERVER), now);
    // Discord refuses an edit of the panel that was open there.
    assert_eq!(actions, [Action::Save(Part::LeftServer(Some(SERVER)))]);
    // A member who cannot open the panel there changes nothing.
    let by_member = match manager_on(OTHER_SERVER, "t2") {
        Event::SlashCommand(command) => Event::SlashCommand(SlashCommand {
            manager: false,
            ..command
        }),
        event => event,
    };
    assert_eq!(
        core.handle(by_member, now),
        panel_refusal("t2", "Only officers can use this page.")
    );
    let next = core.handle(manager_on(OTHER_SERVER, "t3"), now);
    assert!(
        matches!(next.first(), Some(Action::PanelRespond { .. })),
        "{next:?}"
    );
    assert_eq!(
        next[1..],
        [
            Action::Save(Part::LeftServer(None)),
            Action::ForgetSettings(SERVER_SETTINGS.to_vec()),
            Action::Save(Part::RolePermissions(Vec::new())),
            Action::Save(Part::GivenJoinRoles(Vec::new())),
            Action::Save(Part::Waitlist(WaitlistState::default())),
            Action::Save(Part::BridgeServer(Some(OTHER_SERVER))),
        ]
    );
    // The officer channel from a variable stays, and the guild channel is gone.
    assert_eq!(
        relay(&mut core, line("Officer > [VIP] Steve [Officer]: hi")).len(),
        1
    );
    assert_eq!(
        relay(&mut core, line("Guild > [VIP] Steve [Member]: hi")),
        []
    );
    assert_eq!(
        without_saves(core.handle(manager_on(SERVER, "t4"), now)),
        panel_refusal("t4", OTHER_SERVER_TEXT)
    );
}

// The adapter leaves out a server that is only unavailable in an outage.
#[test]
fn removal_from_another_server_keeps_the_pin() {
    let mut core = pinned_core();
    let now = Instant::now();
    assert_eq!(
        without_saves(core.handle(Event::RemovedFromServer(OTHER_SERVER), now)),
        []
    );
    assert_eq!(
        without_saves(core.handle(manager_on(OTHER_SERVER, "t1"), now)),
        panel_refusal("t1", OTHER_SERVER_TEXT)
    );
}

const MOVE_QUESTION: &str = "Move the bridge to another server?\n\
    This clears its channels, roles, and role permissions. Then use /config in the other server.";

#[test]
fn moving_to_another_server_asks_first_and_forgets_the_server() {
    let (mut core, now) = ready_core_with(pinned());
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let page = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    assert!(
        values(panel_of(&page)).contains(&("Move to another server", "Move")),
        "{page:?}"
    );
    let by_officer = member_press("cfg:900:move:server", &[], &[OFFICER_ROLE], false, "b2");
    assert_eq!(
        core.handle(by_officer, now),
        panel_refusal("b2", "Only admins can change settings.")
    );
    let asked = core.handle(panel_press("move:server", &[], "b3"), now);
    assert!(text(panel_of(&asked)).contains(MOVE_QUESTION), "{asked:?}");
    assert!(rows(panel_of(&asked)).contains(&vec!["Move", "Cancel"]));
    let cancelled = core.handle(panel_press("cancel_move:server", &[], "b4"), now);
    assert!(!text(panel_of(&cancelled)).contains(MOVE_QUESTION));
    assert!(values(panel_of(&cancelled)).contains(&("Move to another server", "Move")));
    core.handle(panel_press("move:server", &[], "b5"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b6"), now);
    assert_eq!(
        moved[0],
        Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b6".into(),
            },
            response: PanelResponse::Update(panel_view::closed(&[
                "<@7> changed the Discord server: 800 → none".into()
            ])),
        }
    );
    // The entry goes to the log channel of the server that the bridge leaves.
    let entries: Vec<_> = moved
        .iter()
        .filter_map(|action| match action {
            Action::Audit { channel, .. } => Some(*channel),
            _ => None,
        })
        .collect();
    assert_eq!(entries, [Some(LOG_CHANNEL)]);
    assert_eq!(
        audits(&moved),
        ["Discord server · Bridge\n**Before:** 800\n**After:** none"]
    );
    for action in [
        Action::Save(Part::BridgeServer(None)),
        Action::ForgetSettings(SERVER_SETTINGS.to_vec()),
        Action::Save(Part::RolePermissions(Vec::new())),
        Action::Save(Part::GivenJoinRoles(Vec::new())),
        Action::Save(Part::Waitlist(WaitlistState::default())),
    ] {
        assert!(moved.contains(&action), "{action:?} in {moved:?}");
    }
    // The bot is still on the old server, so the sign-up message there closes.
    assert!(
        moved.iter().any(|action| matches!(
            action,
            Action::EditMessage { message, enabled: false, .. } if message.message == MESSAGE_ID
        )),
        "{moved:?}"
    );
    let next = core.handle(manager_on(OTHER_SERVER, "t2"), now);
    assert_eq!(
        pins(&next),
        [&Action::Save(Part::BridgeServer(Some(OTHER_SERVER)))]
    );
}

// The roles that must still leave belong to the server that the bridge leaves.
#[test]
fn moving_to_another_server_clears_the_waiting_role_removals() {
    let role = |id| NonZeroU64::new(id).unwrap();
    let (settings, kept) = pinned();
    let kept = Kept {
        waiting_role_removals: WaitingRemovals {
            dropped: vec![role(33)],
            members: vec![(role(7), vec![role(34)], None)],
        },
        ..kept
    };
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    core.handle(panel_press("move:server", &[], "b2"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b3"), now);
    assert_eq!(waiting_removals(moved), [WaitingRemovals::default()]);
}

// The variable's server wins over the kept one, which then stays as it is.
#[test]
fn the_server_from_a_variable_wins_and_never_moves() {
    let (settings, kept) = pinned();
    let kept = Kept {
        bridge_server: Some(OTHER_SERVER),
        ..kept
    };
    let mut core = core_from((settings.with_server(Some(SERVER)), kept));
    let now = Instant::now();
    assert_eq!(
        without_saves(core.handle(manager_on(OTHER_SERVER, "t1"), now)),
        panel_refusal("t1", OTHER_SERVER_TEXT)
    );
    let opened = core.handle(manager_on(SERVER, "t2"), now);
    assert_eq!(pins(&opened), Vec::<&Action>::new());
    let page = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    assert!(
        !values(panel_of(&page)).contains(&("Move to another server", "Move")),
        "{page:?}"
    );
    for server in [SERVER, OTHER_SERVER] {
        assert_eq!(core.handle(Event::RemovedFromServer(server), now), []);
    }
}

// The guild channel from a variable keeps the bridge on that channel's server, so a move could
// only clear settings.
#[test]
fn a_guild_channel_from_a_variable_hides_the_move() {
    let (settings, kept) = pinned();
    let settings = settings.with_sources(vec![(
        Key::GuildChannel,
        Source::Env {
            var: "HYBRIDGE__DISCORD__GUILD_CHANNEL".into(),
        },
    )]);
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let page = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    assert!(
        !values(panel_of(&page)).contains(&("Move to another server", "Move")),
        "{page:?}"
    );
    let pressed = core.handle(panel_press("confirm_move:server", &[], "b2"), now);
    assert!(
        !pressed.contains(&Action::Save(Part::BridgeServer(None))),
        "{pressed:?}"
    );
}
