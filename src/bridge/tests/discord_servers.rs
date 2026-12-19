use super::panel::{input, panel_of, text};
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
    core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now);
    let elsewhere = BotAccess {
        channels: [(OTHER_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(OTHER_SERVER, elsewhere), now);
    assert_eq!(
        relay(&mut core, line("Officer > [VIP] Steve [Officer]: hi")),
        []
    );
    let overview = core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t2"), now);
    let shown = text(panel_of(&overview));
    assert!(
        shown.contains("The officer channel is off until the bot can view and post in <#43>."),
        "{shown}"
    );
}

fn manager_on(server: NonZeroU64, token: &str) -> Event {
    match input("open:overview", &[], &[], true, token) {
        Event::PanelInput(input) => Event::PanelInput(PanelInput { server, ..input }),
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
        Event::PanelInput(input) => Event::PanelInput(PanelInput {
            manager: false,
            ..input
        }),
        event => event,
    };
    assert_eq!(
        core.handle(by_member, now),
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
        core.handle(manager_on(OTHER_SERVER, "t1"), now),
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
    let press = Event::ButtonPress(ButtonPress {
        interaction: discord_inputs::interaction("b1"),
        button: "link-code".into(),
        user: NonZeroU64::new(9).unwrap(),
        author: user("Alice"),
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
            "Hypixel: connected\nDiscord: connected\nUptime: 2s",
            GREEN,
        );
        assert_eq!(actions[0], reply("t2", status, false), "{server:?}");
    }
}
