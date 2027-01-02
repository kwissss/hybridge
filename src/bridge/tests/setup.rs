use super::feature_permissions::channels;
use super::panel::{PANEL, member_press, open, panel_of, panel_press};
use super::*;

const LINK: &str = "https://www.microsoft.com/link?otc=ABCD1234";

// The blocks above the first topic section, a small divider as `---`, a button as `[label]`, and
// a channel menu as `<placeholder>`.
pub(super) fn top(panel: &Panel) -> String {
    let lines: Vec<String> = panel
        .blocks
        .iter()
        .take_while(
            |block| !matches!(block, Block::Section { button, .. } if button.id.contains(":area:")),
        )
        .map(|block| match block {
            Block::Header { text, .. } | Block::Text(text) | Block::Section { text, .. } => {
                text.clone()
            }
            Block::Divider { big: false } => "---".into(),
            Block::Buttons(buttons) => buttons
                .iter()
                .map(|button| format!("[{}]", button.label))
                .collect(),
            Block::Select(Select::Channel { placeholder, .. }) => format!("<{placeholder}>"),
            other => panic!("not in the top: {other:?}"),
        })
        .collect();
    lines.join("\n")
}

fn officer_opens(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(
        member_press("open:overview", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    ))
    .clone()
}

// The panels that the core edited, by their token.
pub(super) fn redrawn(actions: &[Action]) -> Vec<(&str, &Panel)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel {
                interaction: Interaction { token, .. },
                panel,
            } => Some((token.as_str(), panel)),
            _ => None,
        })
        .collect()
}

fn alerts(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

// The overview of a public panel shows no link or code, because whoever opens the link picks
// the bridge account.
#[test]
fn an_admin_sees_a_log_in_button_and_no_one_sees_the_link_on_the_panel() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    core.handle(Event::LoginPrompt(LINK.into()), now);
    let by_admin = open(&mut core, now);
    assert!(
        by_admin.blocks.contains(&Block::Buttons(vec![PanelButton {
            id: format!("cfg:{PANEL}:login:account"),
            label: "Log in".into(),
            style: Style::Primary,
            disabled: false,
        }])),
        "{by_admin:?}"
    );
    assert_eq!(
        top(&by_admin),
        "## Hybridge settings\n\
        ---\n\
        ### Setup · 1 of 3 done\n\
        ⬜ Log in with the bridge account\n\
        [Log in]\n\
        ⬜ Invite the bridge account to your guild\n\
        -# Run `/g invite <bridge account>` in the game\n\
        ✅ Guild channel <#42>\n\
        ---"
    );
    let by_officer = officer_opens(&mut core, now);
    assert!(
        top(&by_officer).contains("⬜ Log in with the bridge account\n"),
        "{by_officer:?}"
    );
    for panel in [&by_admin, &by_officer] {
        let shown = format!("{panel:?}");
        assert!(!shown.contains("microsoft.com"), "{shown}");
        assert!(!shown.contains("ABCD1234"), "{shown}");
    }
    assert!(
        !format!("{by_officer:?}").contains(":login:"),
        "{by_officer:?}"
    );
}

#[test]
fn log_in_answers_an_admin_with_the_link_and_code_only_they_see() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    assert_eq!(
        core.handle(panel_press("login:account", &[], "b1"), now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: Response::PrivateCard(answer(
                "Microsoft login",
                &format!(
                    "Open {LINK} in a private browser window, and log in with the bridge account, not your own.\nCode: **ABCD1234**"
                ),
                YELLOW,
            )),
        }]
    );
    // The private reply cannot edit the panel, so the panel closes with its own token.
    let closed = core.handle(Event::Tick, now + Duration::from_secs(600));
    assert!(
        closed
            .iter()
            .any(|action| matches!(action, Action::EditPanel { interaction: Interaction { token, .. }, .. } if token == "t1")),
        "{closed:?}"
    );
}

#[test]
fn log_in_refuses_an_officer_or_a_member_without_the_link() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    let control = format!("cfg:{PANEL}:login:account");
    for roles in [&[OFFICER_ROLE][..], &[]] {
        assert_eq!(
            core.handle(member_press(&control, &[], roles, false, "b1"), now),
            [Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(901).unwrap(),
                    token: "b1".into(),
                },
                response: Response::PrivateCard(answer(
                    "Settings",
                    "Only admins can change settings.",
                    RED,
                )),
            }],
            "{roles:?}"
        );
    }
}

#[test]
fn an_open_panel_redraws_on_the_first_link_and_on_the_login() {
    let mut core = core_from(settings());
    let now = Instant::now();
    open(&mut core, now);
    let prompted = core.handle(Event::LoginPrompt(LINK.into()), now);
    let [(token, panel)] = redrawn(&prompted)[..] else {
        panic!("{prompted:?}");
    };
    assert_eq!(token, "t1");
    assert!(format!("{panel:?}").contains(":login:account"), "{panel:?}");
    // The new link edited the panel, and the next edit can come 2 seconds later.
    let logged_in = core.handle(
        account_login("TIDEWATERRRRRRRR"),
        now + Duration::from_secs(2),
    );
    let [(token, panel)] = redrawn(&logged_in)[..] else {
        panic!("{logged_in:?}");
    };
    assert_eq!(token, "t1");
    assert!(
        top(panel).contains("✅ Logged in as **TIDEWATERRRRRRRR**\n"),
        "{panel:?}"
    );
    assert!(!format!("{panel:?}").contains(":login:"), "{panel:?}");
}

#[test]
fn a_fresh_install_shows_every_step_as_not_done() {
    let mut core = core_from(Settings::default());
    // A fresh install has no admin roles, so Manage Server opens the panel.
    let opened = core.handle(
        member_press("open:overview", &[], &[], true, "t1"),
        Instant::now(),
    );
    assert_eq!(
        top(panel_of(&opened)),
        "## Hybridge settings\n\
        ---\n\
        ### Setup · 0 of 3 done\n\
        ⬜ Log in with the bridge account\n\
        ⬜ Invite the bridge account to your guild\n\
        -# Run `/g invite <bridge account>` in the game\n\
        ⬜ Pick the guild channel\n\
        <Guild channel>\n\
        ---\n\
        -# Recommended · 0 of 5 done\n\
        ⬜ Log channel\n\
        ⬜ Officer channel\n\
        ⬜ Officer roles\n\
        ⬜ Admin roles\n\
        ⬜ Hypixel key\n\
        [Log channel][Officer channel][Officer roles][Admin roles][Hypixel key]\n\
        ---"
    );
}

#[test]
fn the_checklist_names_the_guild_and_the_rank_of_the_bridge_account() {
    let (mut core, now) = ranked_core_with((settings().with_guild_channel(None), ranked_kept()));
    assert_eq!(
        top(&open(&mut core, now)),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        ### Setup · 2 of 3 done\n\
        ✅ Logged in as **TIDEWATERRRRRRRR**\n\
        ✅ In the guild **Quiet Harbor Lanterns** (Guild Master)\n\
        ⬜ Pick the guild channel\n\
        <Guild channel>\n\
        ---"
    );
}

// Only an admin gets the channel menu, so the others learn where the setting is.
#[test]
fn an_officer_sees_where_to_set_the_guild_channel_and_no_menu() {
    let (mut core, now) = ranked_core_with((settings().with_guild_channel(None), ranked_kept()));
    let shown = top(&officer_opens(&mut core, now));
    assert!(
        shown.contains("⬜ Set the guild channel under 🗨️\u{2002}Chat\n---"),
        "{shown}"
    );
}

#[test]
fn once_the_required_steps_are_done_the_checklist_gives_way_to_the_status() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    assert_eq!(
        top(&open(&mut core, now)),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        -# 🟢 Guild chat goes to <#42>\n\
        ---\n\
        -# Recommended · 4 of 5 done\n\
        ⬜ Log channel\n\
        ✅ Officer channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel key\n\
        [Log channel]\n\
        ---"
    );
}

#[test]
fn the_overview_is_blurple_while_it_relays_with_nothing_to_fix() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    assert_eq!(open(&mut core, now).color, BLURPLE);
}

#[test]
fn the_overview_turns_yellow_while_it_does_not_relay() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let shown = open(&mut core, now);
    assert_eq!(
        top(&shown),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        🔴 Not connected to Hypixel\n\
        🔴 Guild chat is off: not connected to Hypixel\n\
        ---\n\
        -# Recommended · 4 of 5 done\n\
        ⬜ Log channel\n\
        ✅ Officer channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel key\n\
        [Log channel]\n\
        ---"
    );
    assert_eq!(shown.color, YELLOW);
}

#[test]
fn a_guild_channel_that_the_bot_cannot_use_keeps_its_setup_step_open() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    core.handle(
        bot_access(BotAccess {
            channels: [(GUILD_CHANNEL, false), (OFFICER_CHANNEL, true)].into(),
            manage_roles: true,
            manage_nicknames: true,
            ..BotAccess::default()
        }),
        now,
    );
    assert_eq!(
        top(&open(&mut core, now)),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        ### Setup · 2 of 3 done\n\
        ✅ Logged in as **TIDEWATERRRRRRRR**\n\
        ✅ In the guild **Quiet Harbor Lanterns** (Guild Master)\n\
        ⬜ Guild channel <#42>\n\
        <Guild channel>\n\
        ---\n\
        -# Recommended · 4 of 5 done\n\
        ⬜ Log channel\n\
        ✅ Officer channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel key\n\
        [Log channel]\n\
        ---\n\
        **⚠️ NEEDS ATTENTION**\n\
        ↳ ⚠️ **The guild channel is off** until the bot can view and post in <#42>.\n\
        ---"
    );
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains("\n-# 🟢 Guild chat goes to <#42>\n") && !shown.contains("### Setup"),
        "{shown}"
    );
}

#[test]
fn the_overview_lists_what_needs_attention_in_yellow() {
    let (mut core, now) = ranked_core_with((
        settings()
            .with_log_channel(None)
            .with_verified_role(Some(NonZeroU64::new(31).unwrap())),
        ranked_kept(),
    ));
    core.handle(
        bot_access(BotAccess {
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            manage_nicknames: true,
            ..BotAccess::default()
        }),
        now,
    );
    let shown = open(&mut core, now);
    assert_eq!(
        top(&shown),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        -# 🟢 Guild chat goes to <#42>\n\
        ---\n\
        -# Recommended · 4 of 5 done\n\
        ⬜ Log channel\n\
        ✅ Officer channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel key\n\
        [Log channel]\n\
        ---\n\
        **⚠️ NEEDS ATTENTION**\n\
        ↳ ⚠️ **The officer channel is off** until the bot can view and post in <#43>.\n\
        ↳ ⚠️ **Role sync is off** until the bot has Manage Roles.\n\
        ---"
    );
    assert_eq!(shown.color, YELLOW);
}

#[test]
fn an_open_overview_shows_the_guild_once_the_member_list_names_it() {
    let (mut core, now) = ready_core_with((settings(), ranked_kept()));
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains(
            "⬜ Invite **TIDEWATERRRRRRRR** to your guild\n\
            -# Run `/g invite TIDEWATERRRRRRRR` in the game\n"
        ),
        "{shown}"
    );
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ]);
    let listed = members_page::feed(&mut core, list, now);
    let [(_, panel)] = redrawn(&listed)[..] else {
        panic!("{listed:?}");
    };
    assert!(
        top(panel).contains("\n-# 🟢 Guild chat goes to <#42>\n"),
        "{panel:?}"
    );
}

#[test]
fn setting_the_log_channel_posts_one_status_card_there() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    open(&mut core, now);
    let actions = core.handle(panel_press("set:discord.log_channel", &["555"], "b1"), now);
    assert_eq!(
        alerts(&actions),
        [&Action::Alert {
            tag: None,
            failed_try: None,
            channel: NonZeroU64::new(555),
            kind: AlertKind::BridgeStatus,
            role: None,
            card: Card {
                footnote: None,
                spaced: false,
                undivided_buttons: false,
                color: Some(GREEN),
                head: None,
                waits: None,
                sections: vec![
                    "**Bridge status**\n\
                    -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
                    -# 🟢 Guild chat goes to <#42>"
                        .into()
                ],
                buttons: Vec::new(),
            },
        }]
    );
    let cleared = core.handle(panel_press("set:discord.log_channel", &[], "b2"), now);
    assert_eq!(alerts(&cleared), Vec::<&Action>::new());
}

#[test]
fn the_status_card_says_guild_chat_is_off_without_a_guild_channel() {
    let (mut core, now) = ranked_core_with((
        settings().with_log_channel(None).with_guild_channel(None),
        ranked_kept(),
    ));
    open(&mut core, now);
    let actions = core.handle(panel_press("set:discord.log_channel", &["555"], "b1"), now);
    let [Action::Alert { card, .. }] = alerts(&actions)[..] else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card.sections[0],
        "**Bridge status**\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        🔴 Guild chat is off: no guild channel is set"
    );
}

const PICKED_LOG_CHANNEL: NonZeroU64 = NonZeroU64::new(555).unwrap();

#[test]
fn the_status_card_names_the_current_problems() {
    let mut core = core_from(settings().with_log_channel(None));
    let now = Instant::now();
    core.handle(
        bot_access(BotAccess {
            channels: [
                (GUILD_CHANNEL, true),
                (OFFICER_CHANNEL, false),
                (PICKED_LOG_CHANNEL, true),
            ]
            .into(),
            ..BotAccess::default()
        }),
        now,
    );
    open(&mut core, now);
    let actions = core.handle(panel_press("set:discord.log_channel", &["555"], "b1"), now);
    assert_eq!(
        alerts(&actions),
        [&Action::Alert {
            tag: None,
            failed_try: None,
            channel: Some(PICKED_LOG_CHANNEL),
            kind: AlertKind::BridgeStatus,
            role: None,
            card: Card {
                footnote: None,
                spaced: false,
                undivided_buttons: false,
                color: Some(YELLOW),
                head: None,
                waits: None,
                sections: vec![
                    "**Bridge status**\n\
                    🔴 Not connected to Hypixel\n\
                    🔴 Guild chat is off: not connected to Hypixel"
                        .into(),
                    "**⚠️ NEEDS ATTENTION**\n\
                    ↳ ⚠️ **The officer channel is off** until the bot can view and post in <#43>."
                        .into(),
                ],
                buttons: Vec::new(),
            },
        }]
    );
}

#[test]
fn after_a_guild_the_checklist_points_to_the_invitation_in_the_log_channel() {
    let kept = Kept {
        been_in_guild: true,
        ..ranked_kept()
    };
    let (mut core, now) = ready_core_with((settings(), kept));
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains(
            "⬜ Invite **TIDEWATERRRRRRRR** to your guild, then press Accept on the invitation in the log channel\n"
        ),
        "{shown}"
    );
}

// A variable can set a channel that the bot's server doesn't have, and before Discord tells the
// bot's access, nobody knows whether the bot can post. Either way the step stays open.
#[test]
fn a_guild_channel_that_discord_has_not_confirmed_keeps_its_setup_step_open() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    let unknown = top(&open(&mut core, now));
    assert!(
        unknown.contains("\n⬜ Guild channel <#42>\n<Guild channel>"),
        "{unknown}"
    );
    let officer_channel_only = BotAccess {
        channels: [(OFFICER_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, officer_channel_only), now);
    let missing = top(&open(&mut core, now));
    assert!(
        missing.contains("\n⬜ Guild channel <#42>\n<Guild channel>"),
        "{missing}"
    );
}
