use super::panel::{member_press, open, panel_of, panel_press, text};
use super::*;

#[test]
fn the_overview_ends_with_the_last_change_and_the_bridge_page_lists_five() {
    let (mut core, now) = ready_core_with(settings().with_version("0.1.4"));
    let before = open(&mut core, now);
    assert_eq!(
        before.blocks.last(),
        Some(&Block::Text("-# Hybridge 0.1.4".into()))
    );
    for prefix in ["?", ".", "+", "$", "%", "&"] {
        core.handle(panel_press("text:commands.prefix", &[prefix], "b1"), now);
    }
    let overview = core.handle(panel_press("area:overview", &[], "b2"), now);
    assert_eq!(
        panel_of(&overview).blocks.last(),
        Some(&Block::Text(
            "-# Hybridge 0.1.4 · Last change by <@7> · <t:1700000002:R>".into()
        ))
    );
    let bridge = core.handle(panel_press("area:bridge_topic", &[], "b3"), now);
    let shown = text(panel_of(&bridge));
    assert!(
        shown.ends_with(
            "\n-# **Recent changes**\n\
            -# <@7> set the command prefix to `&` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `%` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `$` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `+` · <t:1700000002:R>\n\
            -# <@7> set the command prefix to `.` · <t:1700000002:R>"
        ),
        "{shown}"
    );
}

#[test]
fn an_officers_overview_ends_with_the_version_without_the_last_change() {
    let (mut core, now) = ready_core_with(settings().with_version("0.1.4"));
    open(&mut core, now);
    core.handle(panel_press("text:commands.prefix", &["?"], "b1"), now);
    let overview = core.handle(
        member_press("open:overview", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    );
    assert_eq!(
        panel_of(&overview).blocks.last(),
        Some(&Block::Text("-# Hybridge 0.1.4".into()))
    );
}

#[test]
fn the_bridge_page_says_when_nothing_changed_yet() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let bridge = core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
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
        bot_access(BotAccess {
            manage_roles: false,
            manage_nicknames: false,
            owner: None,
            top_role: 5,
            role_positions: [(NonZeroU64::new(31).unwrap(), 9)].into(),
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            icon: None,
            channel_permissions: HashMap::new(),
        }),
        now,
    );
    let shown = text(&open(&mut core, now));
    for problem in [
        "↳ ⚠️ **The officer channel is off** until the bot can view and post in <#43>.",
        "↳ ⚠️ **Role sync is off** until the bot has Manage Roles.",
        "↳ ⚠️ **Move the bot's role** above <@&31>.",
        "↳ ⚠️ **Nickname sync is off** until the bot has Manage Nicknames.",
    ] {
        assert!(shown.contains(problem), "{problem}\n{shown}");
    }
}

#[test]
fn the_overview_warns_about_a_join_role_above_the_bot_and_the_members_topic_shows_it() {
    let join = NonZeroU64::new(36).unwrap();
    let (mut core, now) = connected_core_with(settings().with_join_roles(vec![join]));
    core.handle(
        bot_access(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            owner: None,
            top_role: 5,
            role_positions: [(join, 9)].into(),
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, true)].into(),
            icon: None,
            channel_permissions: HashMap::new(),
        }),
        now,
    );
    let shown = text(&open(&mut core, now));
    assert!(
        shown.contains("↳ ⚠️ **Move the bot's role** above <@&36>."),
        "{shown}"
    );
    let topic = text(panel_of(
        &core.handle(panel_press("area:members_topic", &[], "b1"), now),
    ));
    assert!(topic.contains(" · Join <@&36> · "), "{topic}");
}

// The member list of a made-up guild, in the shape of a captured /g members.
pub(super) const FOXES_LIST: [&str; 12] = [
    "-----------------------------------------------------",
    "Guild Name: Lunar Foxes",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "                             -- Member --",
    "[VIP] Steve ●  [MVP+] Alex ●  ",
    "Total Members: 3",
    "Online Members: 2",
    "Offline Members: 1",
    "-----------------------------------------------------",
];

pub(super) fn header(panel: &Panel) -> (&str, Option<&str>) {
    match panel.blocks.first() {
        Some(Block::Header { text, avatar }) => (text, avatar.as_deref()),
        other => panic!("no header: {other:?}"),
    }
}

// The overview asks for the member list, which comes 6 seconds later.
fn list_comes(core: &mut Core, opened: Vec<Action>, now: Instant) -> Vec<Action> {
    sends_over_time(core, opened, now);
    let later = now + Duration::from_secs(6);
    FOXES_LIST
        .iter()
        .flat_map(|text| core.handle(line(text), later))
        .collect()
}

#[test]
fn an_open_overview_takes_the_guilds_name_and_size_from_the_member_list() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert_eq!(header(panel_of(&opened)).0, "## Hybridge settings");
    let listed = list_comes(&mut core, opened, now);
    let edits: Vec<&Action> = listed
        .iter()
        .filter(|action| matches!(action, Action::EditPanel { .. }))
        .collect();
    let [
        Action::EditPanel {
            interaction: Interaction { token, .. },
            panel,
        },
    ] = &edits[..]
    else {
        panic!("{listed:?}");
    };
    assert_eq!(token, "t1");
    assert_eq!(
        header(panel).0,
        "## Lunar Foxes\n-# Hybridge settings · 3/125 members · 2 online"
    );
}

#[test]
fn the_overview_is_hybridge_settings_again_once_the_account_leaves_its_guild() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    list_comes(&mut core, opened, now);
    let later = now + Duration::from_secs(7);
    core.handle(line(super::account_leaves::LEFT), later);
    assert_eq!(header(&open(&mut core, later)).0, "## Hybridge settings");
}

#[test]
fn the_overview_shows_the_discord_servers_icon_and_no_picture_without_one() {
    let (mut core, now) = ready_core();
    assert_eq!(header(&open(&mut core, now)).1, None);
    let icon = "https://cdn.discordapp.com/icons/40/0123456789abcdef0123456789abcdef.png";
    core.handle(
        bot_access(BotAccess {
            icon: Some(icon.into()),
            ..BotAccess::default()
        }),
        now,
    );
    assert_eq!(header(&open(&mut core, now)).1, Some(icon));
}
