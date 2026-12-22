use super::panel::{PANEL, linked_pages, member_press, open, panel_of, panel_press};
use super::*;

#[test]
fn a_manager_of_another_server_cannot_open_the_panel() {
    let (mut core, now) = ready_core();
    core.handle(bot_access(BotAccess::default()), now);
    let on_other = match member_press("open:overview", &[], &[], true, "t1") {
        Event::SlashCommand(command) => Event::SlashCommand(SlashCommand {
            server: Some(OTHER_SERVER),
            ..command
        }),
        event => event,
    };
    assert_eq!(
        core.handle(on_other, now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(PANEL).unwrap(),
                token: "t1".into(),
            },
            response: Response::PrivateCard(answer(
                "Settings",
                "This bridge belongs to another Discord server. Change its settings there.",
                RED,
            )),
        }]
    );
    open(&mut core, now);
}

#[test]
fn a_deleted_guild_channel_keeps_the_panel_open_to_its_server() {
    let (mut core, now) = ready_core();
    core.handle(
        access_on(
            OTHER_SERVER,
            BotAccess {
                channels: [(OFFICER_CHANNEL, true)].into(),
                ..BotAccess::default()
            },
        ),
        now,
    );
    open(&mut core, now);
}

#[test]
fn a_form_does_not_keep_the_panel_open_past_its_token() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    // A form opened later and then dismissed sends nothing more.
    core.handle(
        panel_press("form:commands.prefix", &[], "b1"),
        now + Duration::from_secs(540),
    );
    let closed = core.handle(Event::Tick, now + Duration::from_secs(600));
    assert!(
        closed
            .iter()
            .any(|action| matches!(action, Action::EditPanel { interaction: Interaction { token, .. }, .. } if token == "t1")),
        "{closed:?}"
    );
}

fn refusal(actions: &[Action]) -> String {
    match actions {
        [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] => card_text(card),
        other => panic!("no private refusal: {other:?}"),
    }
}

fn sections(actions: &[Action]) -> Vec<String> {
    let Some(Action::PanelRespond {
        response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
        ..
    }) = actions.first()
    else {
        panic!("no panel: {actions:?}");
    };
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Section { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_officer_sees_only_the_topics_and_pages_they_may_use() {
    let (mut core, now) = ready_core();
    let officer =
        |control: &str, token: &str| member_press(control, &[], &[OFFICER_ROLE], false, token);
    let overview = core.handle(officer("open:overview", "t1"), now);
    assert_eq!(
        sections(&overview),
        [
            "### 👥\u{2002}Members\n-# Member list, joining, bans",
            "### 🗨️\u{2002}Chat\n-# The guild's MOTD",
        ]
    );
    assert_eq!(
        linked_pages(panel_of(&overview)),
        ["members_topic", "chat_topic"]
    );
    let members = core.handle(
        officer(&format!("cfg:{PANEL}:area:members_topic"), "b1"),
        now,
    );
    assert_eq!(
        linked_pages(panel_of(&members)),
        ["members", "joining", "bans", "overview"]
    );
    let shown = sections(&members);
    assert_eq!(
        shown[2], "### 🚫\u{2002}Bans\n-# No player is banned",
        "{shown:?}"
    );
    assert_eq!(
        shown[1], "### 🚪\u{2002}Joining\n-# Auto-accept off · Welcome off",
        "{shown:?}"
    );
    let chat = core.handle(officer(&format!("cfg:{PANEL}:area:chat_topic"), "b2"), now);
    assert_eq!(linked_pages(panel_of(&chat)), ["motd", "overview"]);
    let by_admin = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    assert_eq!(
        linked_pages(panel_of(&by_admin)),
        ["members_topic", "chat_topic", "staff", "bridge_topic"]
    );
}

#[test]
fn an_officer_cannot_open_or_use_an_admin_page() {
    let (mut core, now) = ready_core();
    let officer =
        |control: &str, token: &str| member_press(control, &[], &[OFFICER_ROLE], false, token);
    assert_eq!(
        refusal(&core.handle(officer("open:channels", "t0"), now)),
        "Only admins can change settings."
    );
    open(&mut core, now);
    for control in [
        "area:channels",
        "set:discord.officer_channel",
        "toggle:discord.sync_nicknames",
        "reset:messages",
    ] {
        let actions = core.handle(officer(&format!("cfg:{PANEL}:{control}"), "b1"), now);
        assert_eq!(
            refusal(&actions),
            "Only admins can change settings.",
            "{control}"
        );
    }
    let page = core.handle(officer(&format!("cfg:{PANEL}:area:motd"), "b2"), now);
    assert!(
        matches!(page.first(), Some(Action::PanelRespond { .. })),
        "{page:?}"
    );
}

#[test]
fn a_member_without_a_staff_role_cannot_open_the_panel() {
    let (mut core, now) = ready_core();
    let actions = core.handle(member_press("open:overview", &[], &[], false, "t1"), now);
    assert_eq!(refusal(&actions), "Only officers can use this page.");
    open(&mut core, now);
    let control = format!("cfg:{PANEL}:area:motd");
    let actions = core.handle(member_press(&control, &[], &[], false, "b1"), now);
    assert_eq!(refusal(&actions), "Only officers can use this page.");
    let actions = core.handle(member_press("cfg:reopen", &[], &[], false, "b2"), now);
    assert_eq!(refusal(&actions), "Only officers can use this page.");
}

#[test]
fn open_again_on_a_closed_panel_opens_the_overview_in_its_place() {
    // A fresh core holds no open panel, as after a restart.
    let (mut core, now) = ready_core();
    let officer =
        |control: &str, token: &str| member_press(control, &[], &[OFFICER_ROLE], false, token);
    // The press's interaction ID names the new panel.
    let pages = |actions: &[Action]| -> Vec<String> {
        panel_of(actions)
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Section { button, .. } => Some(button.id.clone()),
                _ => None,
            })
            .collect()
    };
    let actions = core.handle(officer("cfg:reopen", "b1"), now);
    let Some(Action::PanelRespond {
        interaction,
        response: PanelResponse::Update(_),
    }) = actions.first()
    else {
        panic!("no update in place: {actions:?}");
    };
    assert_eq!(interaction.token, "b1");
    assert_eq!(
        pages(&actions),
        ["cfg:901:area:members_topic", "cfg:901:area:chat_topic"]
    );
    let chat = core.handle(officer("cfg:901:area:chat_topic", "b2"), now);
    assert_eq!(pages(&chat), ["cfg:901:area:motd"]);
}

// A panel left open across a restart keeps buttons that lead nowhere, so the stop closes it.
#[test]
fn a_stop_closes_every_open_panel() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(panel_press("toggle:discord.auto_link", &[], "b1"), now);
    let stop = core.handle(
        Event::ShuttingDown(StopReason::Sigterm),
        now + Duration::from_secs(60),
    );
    let closed: Vec<(&str, String)> = stop
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel {
                interaction: Interaction { token, .. },
                panel,
            } => Some((token.as_str(), super::panel::text(panel))),
            _ => None,
        })
        .collect();
    assert_eq!(
        closed,
        [(
            "b1",
            "### Settings panel closed\n1 setting changed:\n- <@7> changed the auto-link: off → on"
                .to_string()
        )]
    );
}

// Discord sends /config without its area option when the member picks none.
#[test]
fn config_without_an_area_opens_the_overview() {
    let (mut core, now) = ready_core();
    let Event::SlashCommand(command) =
        member_press("open:members_topic", &[], &[OFFICER_ROLE], false, "t1")
    else {
        unreachable!()
    };
    let without_area = Event::SlashCommand(SlashCommand {
        arguments: Vec::new(),
        ..command
    });
    let overview = core.handle(without_area, now);
    assert_eq!(
        linked_pages(panel_of(&overview)),
        ["members_topic", "chat_topic"]
    );
}
