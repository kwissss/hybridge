use super::panel::{click, input, open, panel_of};
use super::*;

const LINK: &str = "https://www.microsoft.com/link?otc=ABCD1234";

fn header(panel: &Panel) -> &str {
    match panel.blocks.first() {
        Some(Block::Header { text, .. }) => text,
        other => panic!("no header: {other:?}"),
    }
}

fn officer_opens(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(
        input("open:overview", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    ))
    .clone()
}

// The panels that the core edited, by their token.
fn redrawn(actions: &[Action]) -> Vec<(&str, &Panel)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { token, panel } => Some((token.as_str(), panel)),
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

#[test]
fn an_admin_sees_the_login_link_and_code_and_an_officer_does_not() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    let shown = header(&open(&mut core, now)).to_string();
    assert!(
        shown.contains(&format!(
            "❌ Log in the bridge account\nOpen {LINK} and log in with the bridge account.\nCode: **ABCD1234**"
        )),
        "{shown}"
    );
    let by_officer = header(&officer_opens(&mut core, now)).to_string();
    assert!(
        by_officer.contains("❌ Log in the bridge account\n"),
        "{by_officer}"
    );
    assert!(!by_officer.contains("microsoft.com"), "{by_officer}");
    assert!(!by_officer.contains("ABCD1234"), "{by_officer}");
}

#[test]
fn an_open_panel_redraws_on_a_new_link_and_on_the_login() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    let newer = "https://www.microsoft.com/link?otc=WXYZ9876";
    let prompted = core.handle(Event::LoginPrompt(newer.into()), now);
    let [(token, panel)] = redrawn(&prompted)[..] else {
        panic!("{prompted:?}");
    };
    assert_eq!(token, "t1");
    assert!(header(panel).contains("Code: **WXYZ9876**"), "{panel:?}");
    let logged_in = core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    let [(token, panel)] = redrawn(&logged_in)[..] else {
        panic!("{logged_in:?}");
    };
    assert_eq!(token, "t1");
    assert!(
        header(panel).contains("✅ Logged in as **KRISTIAAAAAAAAAN**\n"),
        "{panel:?}"
    );
    assert!(!header(panel).contains("microsoft.com"), "{panel:?}");
}

#[test]
fn a_fresh_install_shows_every_step_as_not_done() {
    let mut core = core_from(Settings::default());
    // A fresh install has no admin roles, so Manage Server opens the panel.
    let opened = core.handle(input("open:overview", &[], &[], true, "t1"), Instant::now());
    assert_eq!(
        header(panel_of(&opened)),
        "## Hybridge settings\n\
        **Setup**\n\
        ❌ Log in the bridge account\n\
        ❌ Invite the bridge account to your guild\n\
        ❌ Set the guild channel under 🗨️ Chat\n\
        **Optional**\n\
        ➖ Log channel\n\
        ➖ Officer roles\n\
        ➖ Admin roles\n\
        ➖ Hypixel API key"
    );
}

#[test]
fn the_checklist_names_the_guild_and_the_rank_of_the_bridge_account() {
    let (mut core, now) = ranked_core_with((settings().with_guild_channel(None), ranked_kept()));
    assert_eq!(
        header(&open(&mut core, now)),
        "## Hybridge settings\n\
        **Setup**\n\
        ✅ Logged in as **KRISTIAAAAAAAAAN**\n\
        ✅ In the guild **TEST Guild Pls Ignore** as Guild Master\n\
        ❌ Set the guild channel under 🗨️ Chat\n\
        **Optional**\n\
        ✅ Log channel\n\
        ✅ Officer roles\n\
        ✅ Admin roles\n\
        ✅ Hypixel API key"
    );
}

#[test]
fn once_the_required_steps_are_done_the_checklist_shrinks_to_the_status() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    assert_eq!(
        header(&open(&mut core, now)),
        "## Hybridge settings\nRelaying guild chat"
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
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let shown = open(&mut core, now);
    assert_eq!(
        header(&shown),
        "## Hybridge settings\nNot relaying: not connected to Hypixel"
    );
    assert_eq!(shown.color, YELLOW);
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
        Event::BotAccess(BotAccess {
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            manage_nicknames: true,
            ..BotAccess::default()
        }),
        now,
    );
    let shown = open(&mut core, now);
    assert_eq!(
        header(&shown),
        "## Hybridge settings\n\
        Relaying guild chat\n\
        **Needs attention**\n\
        The officer channel is off until the bot can view and post in <#43>.\n\
        Give the bot Manage Roles to turn on role sync."
    );
    assert_eq!(shown.color, YELLOW);
}

#[test]
fn an_open_overview_shows_the_guild_once_the_member_list_names_it() {
    let (mut core, now) = ready_core_with((settings(), ranked_kept()));
    let shown = header(&open(&mut core, now)).to_string();
    assert!(
        shown.contains("❌ Invite **KRISTIAAAAAAAAAN** to your guild\n"),
        "{shown}"
    );
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
    ]);
    let listed = members_page::feed(&mut core, list, now);
    let [(_, panel)] = redrawn(&listed)[..] else {
        panic!("{listed:?}");
    };
    assert_eq!(header(panel), "## Hybridge settings\nRelaying guild chat");
}

#[test]
fn setting_the_log_channel_posts_one_status_card_there() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    open(&mut core, now);
    let actions = core.handle(click("set:discord.log_channel", &["555"], "b1"), now);
    assert_eq!(
        alerts(&actions),
        [&Action::Alert {
            channel: NonZeroU64::new(555),
            card: titled(
                "Bridge status",
                "",
                GREEN,
                &[
                    ("Hypixel", "connected"),
                    ("Discord", "connected"),
                    ("Bridge account", "KRISTIAAAAAAAAAN"),
                    ("Guild", "TEST Guild Pls Ignore (Guild Master)"),
                ]
            ),
        }]
    );
    let cleared = core.handle(click("set:discord.log_channel", &[], "b2"), now);
    assert_eq!(alerts(&cleared), Vec::<&Action>::new());
}

#[test]
fn the_status_card_names_the_current_problems() {
    let mut core = core_from(settings().with_log_channel(None));
    let now = Instant::now();
    core.handle(
        Event::BotAccess(BotAccess {
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            ..BotAccess::default()
        }),
        now,
    );
    open(&mut core, now);
    let actions = core.handle(click("set:discord.log_channel", &["555"], "b1"), now);
    assert_eq!(
        alerts(&actions),
        [&Action::Alert {
            channel: NonZeroU64::new(555),
            card: titled(
                "Bridge status",
                "",
                YELLOW,
                &[
                    ("Hypixel", "not connected"),
                    ("Discord", "not connected"),
                    ("Bridge account", "not logged in"),
                    ("Guild", "none"),
                    (
                        "Problems",
                        "Not relaying: not connected to Hypixel\n\
                        The officer channel is off until the bot can view and post in <#43>."
                    ),
                ]
            ),
        }]
    );
}

#[test]
fn the_overview_reads_the_member_list_for_the_guild() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now);
    assert!(
        sends_over_time(&mut core, opened, now).contains(&Action::SendInGame("g members".into())),
        "the member list was not read"
    );
}
