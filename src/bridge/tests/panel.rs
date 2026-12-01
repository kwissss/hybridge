use super::*;

const PANEL: u64 = 900;
const MEMBER: u64 = 7;

fn input(control: &str, values: &[&str], roles: &[u64], manager: bool, token: &str) -> Event {
    Event::PanelInput(PanelInput {
        interaction: Interaction {
            id: NonZeroU64::new(if control.starts_with("open:") {
                PANEL
            } else {
                901
            })
            .unwrap(),
            token: token.into(),
        },
        control: control.into(),
        values: values.iter().map(|&value| value.into()).collect(),
        user: NonZeroU64::new(MEMBER).unwrap(),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager,
    })
}

// An admin's click on the open panel.
fn click(control: &str, values: &[&str], token: &str) -> Event {
    input(
        &format!("cfg:{PANEL}:{control}"),
        values,
        &[ADMIN_ROLE],
        false,
        token,
    )
}

fn text(panel: &Panel) -> String {
    let mut lines = Vec::new();
    for block in &panel.blocks {
        match block {
            Block::Header { text, .. } | Block::Text(text) | Block::Section { text, .. } => {
                lines.push(text.clone())
            }
            _ => {}
        }
    }
    lines.join("\n")
}

fn panel_of(actions: &[Action]) -> &Panel {
    match actions.first() {
        Some(Action::PanelRespond {
            response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
            ..
        }) => panel,
        other => panic!("no panel: {other:?}"),
    }
}

fn open(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now)).clone()
}

fn audits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { embed, .. } => Some(embed.description.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn manage_server_or_an_admin_role_opens_the_panel() {
    let (mut core, now) = ready_core();
    let refused = core.handle(
        input("open:overview", &[], &[OFFICER_ROLE], false, "t0"),
        now,
    );
    let [
        Action::Respond {
            response:
                Response::Embed {
                    embed,
                    ephemeral: true,
                },
            ..
        },
    ] = refused.as_slice()
    else {
        panic!("{refused:?}");
    };
    assert_eq!(embed.description, "Only admins can change settings.");
    let by_manager = core.handle(input("open:overview", &[], &[], true, "t1"), now);
    assert!(text(panel_of(&by_manager)).contains("✅ Relaying guild chat"));
    let shown = text(&open(&mut core, now));
    assert!(shown.contains("Guild <#42> · Officer <#43>"), "{shown}");
    assert!(shown.contains("Log <#45> · Notifications <#42>"), "{shown}");
}

#[test]
fn a_member_without_access_cannot_use_a_panel() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let control = format!("cfg:{PANEL}:set:discord.officer_channel");
    let actions = core.handle(input(&control, &["99"], &[OFFICER_ROLE], false, "b1"), now);
    assert!(
        matches!(
            actions.as_slice(),
            [Action::Respond {
                response: Response::Embed {
                    ephemeral: true,
                    ..
                },
                ..
            }]
        ),
        "{actions:?}"
    );
}

#[test]
fn a_new_officer_channel_applies_at_once_and_is_saved_and_audited() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let actions = core.handle(click("set:discord.officer_channel", &["99"], "b1"), now);
    assert!(
        actions.contains(&Action::SaveSetting(Change {
            at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_002),
            member: NonZeroU64::new(MEMBER).unwrap(),
            setting: "discord.officer_channel".into(),
            old: Some("43".into()),
            new: Some("99".into()),
        })),
        "{actions:?}"
    );
    assert_eq!(
        audits(&actions),
        ["<@7> changed the officer chat channel from <#43> to <#99>."]
    );
    let relayed = core.handle(line("Officer > [MVP+] Steve [Officer]: hi"), now);
    let later = core.handle(Event::Tick, now + Duration::from_secs(2));
    let channels: Vec<NonZeroU64> = relayed
        .iter()
        .chain(&later)
        .filter_map(|action| match action {
            Action::PostEmbeds { channel, .. } => Some(*channel),
            _ => None,
        })
        .collect();
    assert_eq!(channels, [NonZeroU64::new(99).unwrap()]);
}

#[test]
fn a_cleared_guild_channel_stops_the_relay() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(click("set:discord.guild_channel", &[], "b1"), now);
    let shown = text(panel_of(
        &core.handle(click("area:overview", &[], "b2"), now),
    ));
    assert!(
        shown.contains("⏸️ Not relaying: no guild chat channel is set"),
        "{shown}"
    );
}

#[test]
fn a_new_log_channel_gets_the_audit_entry_of_its_own_change() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let actions = core.handle(click("set:discord.log_channel", &["555"], "b1"), now);
    let channels: Vec<Option<NonZeroU64>> = actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { channel, .. } => Some(*channel),
            _ => None,
        })
        .collect();
    assert_eq!(channels, [NonZeroU64::new(555)]);
}

#[test]
fn a_setting_from_the_environment_is_locked() {
    let (mut core, now) = connected_core_with(Settings {
        sources: vec![(
            Key::OfficerChannel,
            Source::Env {
                var: "HYBRIDGE__DISCORD__OFFICER_CHANNEL".into(),
            },
        )],
        ..settings()
    });
    open(&mut core, now);
    let actions = core.handle(click("set:discord.officer_channel", &["99"], "b1"), now);
    assert!(audits(&actions).is_empty(), "{actions:?}");
    let page = core.handle(click("area:channels", &[], "b2"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("Set by `HYBRIDGE__DISCORD__OFFICER_CHANNEL`, so it cannot change here."),
        "{shown}"
    );
    let pickers = panel_of(&page)
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::Select(Select::Channel { id, .. }) if id.ends_with("officer_channel")))
        .count();
    assert_eq!(pickers, 0);
}

#[test]
fn filtered_words_stay_out_of_the_panel_and_the_audit_entry() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(
        click("text:relay.filtered_words", &["secret\nhidden word"], "b1"),
        now,
    );
    let form = core.handle(click("form:relay.filtered_words", &[], "b2"), now);
    let [
        Action::PanelRespond {
            response: PanelResponse::Form {
                value, long: true, ..
            },
            ..
        },
    ] = form.as_slice()
    else {
        panic!("{form:?}");
    };
    assert_eq!(value, "secret\nhidden word");
    let actions = core.handle(
        click("text:relay.filtered_words", &["secret\nnew"], "b3"),
        now,
    );
    assert_eq!(
        audits(&actions),
        ["<@7> changed the filtered words: 1 added, 1 removed."]
    );
    let shown = text(panel_of(&core.handle(click("area:relay", &[], "b4"), now)));
    assert!(shown.contains("Filtered words · 2 words"), "{shown}");
    let overview = text(panel_of(
        &core.handle(click("area:overview", &[], "b5"), now),
    ));
    assert!(
        !overview.contains("secret") && !shown.contains("secret"),
        "{overview}"
    );
}

#[test]
fn a_prefix_with_spaces_is_refused_privately() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let actions = core.handle(click("text:commands.prefix", &["a b"], "b1"), now);
    let [
        Action::Respond {
            response:
                Response::Embed {
                    embed,
                    ephemeral: true,
                },
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        embed.description,
        "Write the prefix as 1 to 5 characters without spaces."
    );
    let actions = core.handle(click("text:commands.prefix", &["?"], "b2"), now);
    assert_eq!(
        audits(&actions),
        ["<@7> changed the command prefix from `!` to `?`."]
    );
}

#[test]
fn an_idle_panel_closes_into_a_summary_of_its_changes() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let later = now + Duration::from_secs(60);
    core.handle(click("toggle:discord.sync_nicknames", &[], "b1"), later);
    let edits = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::EditPanel { .. }))
            .collect()
    };
    assert_eq!(
        edits(core.handle(Event::Tick, later + Duration::from_secs(599))),
        []
    );
    let closed = edits(core.handle(Event::Tick, later + Duration::from_secs(600)));
    let [Action::EditPanel { token, panel }] = closed.as_slice() else {
        panic!("{closed:?}");
    };
    assert_eq!(token, "b1");
    assert_eq!(
        text(panel),
        "### ⚙️ Settings panel closed\n1 setting changed in it:\n- <@7> changed the nickname sync: off → on\n-# Run `/config` to open it again."
    );
    // The closed panel's controls lead nowhere, also after a restart.
    let gone = core.handle(
        click("area:overview", &[], "b2"),
        later + Duration::from_secs(601),
    );
    assert!(text(panel_of(&gone)).starts_with("### ⚙️ Settings panel closed"));
}

#[test]
fn an_idle_panel_closes_with_the_token_of_its_last_panel_answer() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    core.handle(click("toggle:discord.sync_nicknames", &[], "b1"), now);
    // A form opens as a modal and a refused value gets a private reply, so neither token can edit
    // the panel.
    core.handle(click("form:commands.prefix", &[], "b2"), now);
    core.handle(click("text:commands.prefix", &["a b"], "b3"), now);
    let closed = core.handle(Event::Tick, now + Duration::from_secs(600));
    let tokens: Vec<&str> = closed
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { token, .. } => Some(token.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(tokens, ["b1"]);
}

#[test]
fn a_new_verified_role_syncs_every_linked_member_and_drops_the_old_role() {
    let old = NonZeroU64::new(31).unwrap();
    let (mut core, now) = connected_core_with(Settings {
        links: vec![Link {
            discord: NonZeroU64::new(8).unwrap(),
            minecraft: "Steve".into(),
        }],
        roles: RoleSync {
            verified: Some(old),
            ..RoleSync::default()
        },
        ..settings()
    });
    open(&mut core, now);
    let actions = core.handle(click("set:discord.verified_role", &["32"], "b1"), now);
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: NonZeroU64::new(8).unwrap(),
            add: vec![NonZeroU64::new(32).unwrap()],
            remove: vec![old],
            nickname: None,
        }),
        "{actions:?}"
    );
}

#[test]
fn the_overview_shows_the_last_five_changes() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    for prefix in ["a", "b", "c", "d", "e", "f"] {
        core.handle(click("text:commands.prefix", &[prefix], "b1"), now);
    }
    let shown = text(panel_of(
        &core.handle(click("area:overview", &[], "b2"), now),
    ));
    let recent: Vec<&str> = shown
        .lines()
        .filter(|line| line.starts_with("-# <@7>"))
        .collect();
    assert_eq!(recent.len(), 5, "{shown}");
    assert_eq!(
        recent[0],
        "-# <@7> set the command prefix to `f` · <t:1700000002:R>"
    );
}

#[test]
fn the_overview_warns_about_missing_bot_permissions() {
    let (mut core, now) = connected_core_with(Settings {
        roles: RoleSync {
            verified: Some(NonZeroU64::new(31).unwrap()),
            nicknames: true,
            ..RoleSync::default()
        },
        ..settings()
    });
    core.handle(
        Event::BotAccess(BotAccess {
            manage_roles: false,
            manage_nicknames: false,
            top_role: 5,
            role_positions: [(NonZeroU64::new(31).unwrap(), 9)].into(),
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            avatar: None,
        }),
        now,
    );
    let shown = text(&open(&mut core, now));
    for warning in [
        "⚠️ The bot cannot view or post in <#43>",
        "⚠️ Role sync needs the **Manage Roles** permission",
        "⚠️ Move the bot's role above <@&31>",
        "⚠️ Nickname sync needs the **Manage Nicknames** permission",
    ] {
        assert!(shown.contains(warning), "{warning}\n{shown}");
    }
}

#[test]
fn a_rejected_hypixel_key_alerts_once_and_shows_in_the_panel() {
    let (mut core, now) = ready_core();
    let response = |status: u16| {
        Event::Fetched(Fetched {
            fetch: Fetch::Profiles("abc".into()),
            result: Ok(ApiResponse {
                status,
                body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
                rate_limit: None,
            }),
        })
    };
    let alerts = |actions: Vec<Action>| {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .count()
    };
    assert_eq!(alerts(core.handle(response(403), now)), 1);
    assert_eq!(alerts(core.handle(response(403), now)), 0);
    let shown = text(&open(&mut core, now));
    assert!(shown.contains("API key rejected by Hypixel"), "{shown}");
    core.handle(response(200), now);
    assert_eq!(alerts(core.handle(response(403), now)), 1);
}

#[test]
fn the_role_sync_page_reads_the_ranks_and_shows_them_when_they_arrive() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let page = core.handle(click("area:roles", &[], "b1"), now);
    assert!(text(panel_of(&page)).contains("Reading the guild's ranks from its member list…"));
    let sent = sends_over_time(&mut core, page, now);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let list = [
        "-----------------------------------------------------",
        "Guild Name: TEST Guild Pls Ignore",
        "",
        "                             -- Guild Master --",
        "[VIP+] KRISTIAAAAAAAAAN ●  ",
        "",
        "                             -- Officer --",
        "[VIP] Steve ●  ",
        "Total Members: 2",
        "Online Members: 1",
        "-----------------------------------------------------",
    ];
    let later = now + Duration::from_secs(6);
    let edits: Vec<Action> = list
        .iter()
        .flat_map(|line_text| core.handle(line(line_text), later))
        .filter(|action| matches!(action, Action::EditPanel { .. }))
        .collect();
    let [Action::EditPanel { token, panel }] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert_eq!(token, "b1");
    let ranks: Vec<&str> = panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Select(Select::Roles { placeholder, .. })
                if placeholder.starts_with("Role for") =>
            {
                Some(placeholder.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(ranks, ["Role for Guild Master", "Role for Officer"]);
}

#[test]
fn the_notifications_page_names_its_channel() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let shown = text(panel_of(
        &core.handle(click("area:notifications", &[], "b1"), now),
    ));
    assert!(
        shown.contains("**Posting** · in <#42>, set under Channels"),
        "{shown}"
    );
    core.handle(click("set:guild_notifications.channel", &[], "b2"), now);
    core.handle(click("set:discord.guild_channel", &[], "b3"), now);
    let shown = text(panel_of(
        &core.handle(click("area:notifications", &[], "b4"), now),
    ));
    assert!(
        shown.contains("but no guild channel is set, so nothing is posted"),
        "{shown}"
    );
}

#[test]
fn the_api_key_is_checked_at_start_and_open_panels_show_the_result() {
    let (mut core, now) = ready_core();
    assert!(text(&open(&mut core, now)).contains("API key set, checking it with Hypixel"));
    let checks: Vec<Action> = core
        .handle(Event::CheckKey, now)
        .into_iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect();
    // The panel's own check is still waiting, so the start check adds nothing.
    assert_eq!(checks, []);
    let edits = core.handle(
        Event::Fetched(Fetched {
            fetch: Fetch::KeyCheck,
            result: Ok(ApiResponse {
                status: 200,
                body: r#"{"success":true}"#.into(),
                rate_limit: None,
            }),
        }),
        now,
    );
    let [Action::EditPanel { panel, .. }] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(text(panel).contains("API key working"), "{}", text(panel));
}

#[test]
fn opening_the_panel_checks_an_unchecked_key_once() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now);
    assert!(
        opened.contains(&Action::Fetch(Fetch::KeyCheck)),
        "{opened:?}"
    );
    let again = core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t2"), now);
    assert!(
        !again.contains(&Action::Fetch(Fetch::KeyCheck)),
        "{again:?}"
    );
}

#[test]
fn a_manager_of_another_server_cannot_open_the_panel() {
    let (mut core, now) = ready_core();
    let access = |channel: NonZeroU64| {
        Event::BotAccess(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 5,
            role_positions: HashMap::new(),
            channels: [(channel, true)].into(),
            avatar: None,
        })
    };
    core.handle(access(OTHER_CHANNEL), now);
    assert_eq!(
        core.handle(input("open:overview", &[], &[], true, "t1"), now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(PANEL).unwrap(),
                token: "t1".into(),
            },
            response: Response::Embed {
                embed: answer(
                    "Settings",
                    "This bridge belongs to another Discord server, so its settings cannot change here.",
                    RED,
                ),
                ephemeral: true,
            },
        }]
    );
    core.handle(access(GUILD_CHANNEL), now);
    open(&mut core, now);
}

#[test]
fn a_form_does_not_keep_the_panel_open_past_its_token() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    // A form opened later and then dismissed sends nothing more.
    core.handle(
        click("form:commands.prefix", &[], "b1"),
        now + Duration::from_secs(540),
    );
    let closed = core.handle(Event::Tick, now + Duration::from_secs(600));
    assert!(
        closed
            .iter()
            .any(|action| matches!(action, Action::EditPanel { token, .. } if token == "t1")),
        "{closed:?}"
    );
}
