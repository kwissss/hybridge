use super::*;

pub(super) const PANEL: u64 = 900;
const MEMBER: u64 = 7;

pub(super) fn input(
    control: &str,
    values: &[&str],
    roles: &[u64],
    manager: bool,
    token: &str,
) -> Event {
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
        name: "Alice".into(),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager,
    })
}

// An admin's click on the open panel.
pub(super) fn click(control: &str, values: &[&str], token: &str) -> Event {
    input(
        &format!("cfg:{PANEL}:{control}"),
        values,
        &[ADMIN_ROLE],
        false,
        token,
    )
}

pub(super) fn text(panel: &Panel) -> String {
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

// The labels of the panel's buttons in rows, which show the values of most settings.
pub(super) fn labels(panel: &Panel) -> Vec<&str> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
            _ => None,
        })
        .flatten()
        .map(|button| button.label.as_str())
        .collect()
}

// The labels of each row of buttons.
pub(super) fn rows(panel: &Panel) -> Vec<Vec<&str>> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons.iter().map(|b| b.label.as_str()).collect()),
            _ => None,
        })
        .collect()
}

// The pages that the panel's buttons lead to, in their order.
pub(super) fn linked_pages(panel: &Panel) -> Vec<String> {
    let prefix = format!("cfg:{PANEL}:area:");
    panel
        .blocks
        .iter()
        .flat_map(|block| match block {
            Block::Section { button, .. } => vec![button],
            Block::Buttons(buttons) => buttons.iter().collect(),
            _ => vec![],
        })
        .filter_map(|button| button.id.strip_prefix(&prefix).map(String::from))
        .collect()
}

pub(super) fn panel_of(actions: &[Action]) -> &Panel {
    match actions.first() {
        Some(Action::PanelRespond {
            response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
            ..
        }) => panel,
        other => panic!("no panel: {other:?}"),
    }
}

pub(super) fn open(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now)).clone()
}

pub(super) fn audits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { card, .. } => Some(card_text(card)),
            _ => None,
        })
        .collect()
}

#[test]
fn manage_server_or_an_admin_role_opens_the_panel() {
    let (mut core, now) = ready_core();
    feed_online_list(&mut core, now);
    let by_manager = text(panel_of(
        &core.handle(input("open:overview", &[], &[], true, "t1"), now),
    ));
    assert!(by_manager.contains("🟢 Guild chat ↔ <#42>"), "{by_manager}");
    let shown = text(&open(&mut core, now));
    assert!(shown.contains(" · Log <#45>"), "{shown}");
    let chat = text(panel_of(
        &core.handle(click("area:chat_topic", &[], "b1"), now),
    ));
    assert!(
        chat.contains("Guild <#42> · Officer <#43> · Notifications <#42>"),
        "{chat}"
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
        ["<@7> changed the officer channel from <#43> to <#99>."]
    );
    let relayed = core.handle(line("Officer > [MVP+] Steve [Officer]: hi"), now);
    let later = core.handle(Event::Tick, now + Duration::from_secs(2));
    let channels: Vec<NonZeroU64> = relayed
        .iter()
        .chain(&later)
        .filter_map(|action| match action {
            Action::PostChat(post) => Some(post.channel),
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
        shown.contains("❌ Set the guild channel under 🗨️ Chat"),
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
    let (mut core, now) = connected_core_with(settings().with_sources(vec![(
        Key::OfficerChannel,
        Source::Env {
            var: "HYBRIDGE__DISCORD__OFFICER_CHANNEL".into(),
        },
    )]));
    open(&mut core, now);
    let actions = core.handle(click("set:discord.officer_channel", &["99"], "b1"), now);
    assert!(audits(&actions).is_empty(), "{actions:?}");
    let page = core.handle(click("area:channels", &[], "b2"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("**Officer channel: <#43>** 🔒\n-# Set by `HYBRIDGE__DISCORD__OFFICER_CHANNEL` on the host."),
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
            response: PanelResponse::Form { fields, .. },
            ..
        },
    ] = form.as_slice()
    else {
        panic!("{form:?}");
    };
    assert_eq!(fields[0].value, "secret\nhidden word");
    let actions = core.handle(
        click("text:relay.filtered_words", &["secret\nnew"], "b3"),
        now,
    );
    assert_eq!(
        audits(&actions),
        ["<@7> changed the filtered words: 1 added, 1 removed."]
    );
    let relay = core.handle(click("area:messages", &[], "b4"), now);
    let shown = text(panel_of(&relay));
    assert!(
        labels(panel_of(&relay)).contains(&"Filtered words: 2"),
        "{shown}"
    );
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
            response: Response::PrivateCard(embed),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card_text(embed),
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
        "### Settings panel closed\n1 setting changed:\n- <@7> changed the nickname sync: off → on"
    );
    assert_eq!(labels(panel), ["Open again"]);
    // The closed panel's controls lead nowhere, also after a restart.
    let gone = core.handle(
        click("area:overview", &[], "b2"),
        later + Duration::from_secs(601),
    );
    assert!(text(panel_of(&gone)).starts_with("### Settings panel closed"));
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
    let (mut core, now) = connected_core_with((
        settings().with_verified_role(Some(old)),
        Kept {
            links: vec![super::auto_links::link(8, "Steve")],
            ..Kept::default()
        },
    ));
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
fn the_overview_ends_with_the_last_change_and_the_bridge_page_lists_five() {
    let (mut core, now) = ready_core();
    let before = open(&mut core, now);
    assert!(matches!(
        before.blocks.last(),
        Some(Block::Divider { big: true })
    ));
    for prefix in ["a", "b", "c", "d", "e", "f"] {
        core.handle(click("text:commands.prefix", &[prefix], "b1"), now);
    }
    let overview = core.handle(click("area:overview", &[], "b2"), now);
    assert_eq!(
        panel_of(&overview).blocks.last(),
        Some(&Block::Text(
            "-# Last change by <@7> · <t:1700000002:R>".into()
        ))
    );
    let bridge = core.handle(click("area:bridge_topic", &[], "b3"), now);
    let shown = text(panel_of(&bridge));
    assert!(
        shown.ends_with(
            "\n-# **Recent changes**\n\
            -# <@7> set the command prefix to `f` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `e` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `d` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `c` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `b` · <t:1700000002:R>"
        ),
        "{shown}"
    );
}

#[test]
fn the_bridge_page_says_when_nothing_changed_yet() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let bridge = core.handle(click("area:bridge_topic", &[], "b1"), now);
    let shown = text(panel_of(&bridge));
    assert!(
        shown.ends_with("\n-# **Recent changes**\n-# None yet."),
        "{shown}"
    );
}

#[test]
fn the_overview_names_the_features_that_lack_a_bot_permission() {
    let (mut core, now) = connected_core_with(
        settings()
            .with_verified_role(Some(NonZeroU64::new(31).unwrap()))
            .with_sync_nicknames(true),
    );
    core.handle(
        Event::BotAccess(BotAccess {
            manage_roles: false,
            manage_nicknames: false,
            top_role: 5,
            role_positions: [(NonZeroU64::new(31).unwrap(), 9)].into(),
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            avatar: None,
            elsewhere: Default::default(),
            webhooks: HashMap::new(),
        }),
        now,
    );
    let shown = text(&open(&mut core, now));
    for problem in [
        "The officer channel is off until the bot can view and post in <#43>.",
        "Give the bot Manage Roles to turn on role sync.",
        "Move the bot's role above <@&31>.",
        "Give the bot Manage Nicknames to turn on nickname sync.",
    ] {
        assert!(shown.contains(problem), "{problem}\n{shown}");
    }
}

#[test]
fn the_overview_warns_about_a_join_role_above_the_bot_and_the_members_topic_shows_it() {
    let join = NonZeroU64::new(36).unwrap();
    let (mut core, now) = connected_core_with(settings().with_join_roles(vec![join]));
    core.handle(
        Event::BotAccess(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 5,
            role_positions: [(join, 9)].into(),
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, true)].into(),
            avatar: None,
            elsewhere: Default::default(),
            webhooks: HashMap::new(),
        }),
        now,
    );
    let shown = text(&open(&mut core, now));
    assert!(
        shown.contains("Move the bot's role above <@&36>."),
        "{shown}"
    );
    let topic = text(panel_of(
        &core.handle(click("area:members_topic", &[], "b1"), now),
    ));
    assert!(topic.contains(" · Join <@&36> · "), "{topic}");
}

#[test]
fn a_rejected_hypixel_key_alerts_once_and_shows_in_the_panel() {
    let (mut core, now) = ready_core();
    let response = |status: u16| {
        Event::Fetched(Fetched {
            fetch: Fetch::Profiles(player_uuid("abcabcabcabcabcabcabcabcabcabcab")),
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
fn the_rank_roles_page_reads_the_ranks_and_shows_them_when_they_arrive() {
    let (mut core, now) = ready_core();
    // The overview asks for the member list too.
    let page = core.handle(
        input("open:rank_roles", &[], &[ADMIN_ROLE], false, "b1"),
        now,
    );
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
