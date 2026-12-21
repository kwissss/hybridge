use super::auto_links::directory_knows;
use super::head_emojis::listed;
use super::join_requests::{JOINED, REQUEST};
use super::member_card::{facts, page_open, picks};
use super::member_list::read_list;
use super::members_page::four_members;
use super::page_marks::PAGE_MARKS;
use super::panel::{PANEL, member_press, open, panel_of, panel_press, text};
use super::setup::top;
use super::*;

// Full emoji IDs, which the test helpers keep as they are.
pub(super) const DONE_ID: u64 = 7_000_001;
pub(super) const TODO_ID: u64 = 7_000_002;
pub(super) const NEXT_ID: u64 = 7_000_003;
const DONE: &str = "<:setup_done:7000001>";
const TODO: &str = "<:setup_todo:7000002>";
const NEXT: &str = "<:setup_next:7000003>";
const ONLINE: &str = "<:online:7000004>";
const OFFLINE: &str = "<:offline:7000005>";
const DISCONNECTED: &str = "<:disconnected:7000006>";
const SUCCESS: &str = "<:success:7000007>";
const WARNING: &str = "<:warning:7000008>";
const ERROR_ID: u64 = 7_000_009;
const BANNED: &str = "<:banned:7000010>";
const LINK: &str = "<:link:7000011>";
const REQUEST_MARK: &str = "<:request:7000012>";
const JOINED_MARK: &str = "<:joined:7000014>";

pub(super) const MARKS: [(&str, u64); 17] = [
    ("setup_done", DONE_ID),
    ("setup_todo", TODO_ID),
    ("setup_next", NEXT_ID),
    ("online", 7_000_004),
    ("offline", 7_000_005),
    ("disconnected", 7_000_006),
    ("success", 7_000_007),
    ("warning", 7_000_008),
    ("error", ERROR_ID),
    ("banned", 7_000_010),
    ("link", 7_000_011),
    ("request", 7_000_012),
    ("level", 7_000_013),
    ("joined", 7_000_014),
    ("kicked", 7_000_015),
    ("left", 7_000_016),
    ("blank", 7_000_039),
];

// Lists the emojis, as an app whose marks have the built art: the core knows no art of a listed
// mark, so each upload again gets the listed ID back. The rest of the actions come back.
pub(super) fn list_known(core: &mut Core, emojis: &[(&str, u64)], now: Instant) -> Vec<Action> {
    let mut rest = Vec::new();
    for action in core.handle(listed(emojis), now) {
        match action {
            Action::UploadMark {
                mark,
                replaces: Some(id),
            } if emojis.iter().any(|(name, _)| *name == mark.name()) => {
                core.handle(uploaded(mark, Some(id.get())), now);
            }
            action => rest.push(action),
        }
    }
    rest
}

pub(super) fn list_marks(core: &mut Core, now: Instant) {
    list_known(core, &[&MARKS[..], &PAGE_MARKS].concat(), now);
}

// Every mark uploaded under a 19-digit ID, as long as Discord's IDs get, so text shows its marks
// at their longest.
pub(super) fn list_long_marks(core: &mut Core, now: Instant) {
    let marks: Vec<(&str, u64)> = Mark::ALL
        .iter()
        .zip(1_200_000_000_000_000_000..)
        .map(|(mark, id)| (mark.name(), id))
        .collect();
    list_known(core, &marks, now);
}

pub(super) fn uploads(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::UploadMark { .. }))
        .collect()
}

pub(super) fn uploaded(mark: Mark, id: Option<u64>) -> Event {
    Event::MarkUploaded {
        mark,
        emoji: id.map(|id| NonZeroU64::new(id).unwrap()),
    }
}

// A fresh install, whose panel Manage Server opens as an admin's.
pub(super) fn fresh_core() -> Core {
    core_from(Settings::default())
}

fn manager_opens(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(member_press("open:overview", &[], &[], true, "t1"), now)).clone()
}

#[test]
fn the_marks_that_the_app_lacks_are_uploaded_once_at_the_start() {
    let mut core = fresh_core();
    let now = Instant::now();
    let start = [&[("logo", 1), ("setup_done", DONE_ID)][..], &PAGE_MARKS].concat();
    let actions = list_known(&mut core, &start, now);
    let lacking = [
        Mark::SetupToDo,
        Mark::SetupNext,
        Mark::Online,
        Mark::Offline,
        Mark::Disconnected,
        Mark::Success,
        Mark::Warning,
        Mark::Error,
        Mark::Banned,
        Mark::Link,
        Mark::JoinRequest,
        Mark::SkyBlockLevel,
        Mark::Joined,
        Mark::Kicked,
        Mark::Left,
        Mark::Blank,
    ]
    .map(|mark| Action::UploadMark {
        mark,
        replaces: None,
    });
    assert_eq!(uploads(&actions), lacking.iter().collect::<Vec<_>>());
    let mut again = fresh_core();
    assert_eq!(
        uploads(&list_known(
            &mut again,
            &[&MARKS[..], &PAGE_MARKS].concat(),
            now
        )),
        Vec::<&Action>::new()
    );
}

// A second emoji of the same name would follow an upload after a failed list.
#[test]
fn without_the_list_the_checklist_shows_plain_marks() {
    let mut core = fresh_core();
    let now = Instant::now();
    let actions = core.handle(Event::HeadEmojis(None), now);
    assert_eq!(uploads(&actions), Vec::<&Action>::new());
    assert_eq!(
        top(&manager_opens(&mut core, now)),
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
        ⬜ Hypixel API key\n\
        [Log channel][Officer channel][Officer roles][Admin roles][Hypixel API key]\n\
        ---"
    );
}

#[test]
fn the_first_open_step_gets_the_next_mark_and_the_later_ones_the_to_do_mark() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(
        super::feature_permissions::channels(&[(GUILD_CHANNEL.get(), true)]),
        now,
    );
    list_marks(&mut core, now);
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=A".into()),
        now,
    );
    assert_eq!(
        top(&open(&mut core, now)),
        format!(
            "## Hybridge settings\n\
            ---\n\
            ### Setup · 1 of 3 done\n\
            {NEXT} Log in with the bridge account\n\
            [Log in]\n\
            {TODO} Invite the bridge account to your guild\n\
            -# Run `/g invite <bridge account>` in the game\n\
            {DONE} Guild channel <#42>\n\
            ---"
        )
    );
}

#[test]
fn recommended_items_never_get_the_next_mark() {
    let mut core = fresh_core();
    let now = Instant::now();
    list_marks(&mut core, now);
    let shown = top(&manager_opens(&mut core, now));
    assert!(
        shown.ends_with(&format!(
            "-# Recommended · 0 of 5 done\n\
            {TODO} Log channel\n\
            {TODO} Officer channel\n\
            {TODO} Officer roles\n\
            {TODO} Admin roles\n\
            {TODO} Hypixel API key\n\
            [Log channel][Officer channel][Officer roles][Admin roles][Hypixel API key]\n\
            ---"
        )),
        "{shown}"
    );
}

#[test]
fn an_open_overview_shows_a_mark_once_it_is_uploaded() {
    let mut core = fresh_core();
    let now = Instant::now();
    list_known(
        &mut core,
        &[("setup_done", DONE_ID), ("setup_todo", TODO_ID)],
        now,
    );
    let shown = top(&manager_opens(&mut core, now));
    assert!(
        shown.contains("\n⬜ Log in with the bridge account\n"),
        "{shown}"
    );
    let actions = core.handle(uploaded(Mark::SetupNext, Some(NEXT_ID)), now);
    let redrawn: Vec<String> = actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(top(panel)),
            _ => None,
        })
        .collect();
    let [shown] = &redrawn[..] else {
        panic!("{actions:?}");
    };
    assert!(
        shown.contains(&format!("\n{NEXT} Log in with the bridge account\n")),
        "{shown}"
    );
}

#[test]
fn a_failed_upload_leaves_the_plain_mark() {
    let mut core = fresh_core();
    let now = Instant::now();
    list_known(
        &mut core,
        &[("setup_done", DONE_ID), ("setup_todo", TODO_ID)],
        now,
    );
    core.handle(uploaded(Mark::SetupNext, None), now);
    let shown = top(&manager_opens(&mut core, now));
    assert!(
        shown.contains(&format!(
            "\n⬜ Log in with the bridge account\n{TODO} Invite the bridge account to your guild\n"
        )),
        "{shown}"
    );
}

#[test]
fn an_admin_sees_how_to_invite_the_logged_in_account() {
    let (mut core, now) = ready_core_with((settings(), ranked_kept()));
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains(
            "\n⬜ Invite **TIDEWATERRRRRRRR** to your guild\n\
            -# Run `/g invite TIDEWATERRRRRRRR` in the game\n"
        ),
        "{shown}"
    );
    let by_officer = panel_of(&core.handle(
        member_press("open:overview", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    ))
    .clone();
    assert!(!top(&by_officer).contains("/g invite"), "{by_officer:?}");
}

#[test]
fn the_invite_line_keeps_the_hint_about_the_invitation_in_the_log_channel() {
    let kept = Kept {
        been_in_guild: true,
        ..ranked_kept()
    };
    let (mut core, now) = ready_core_with((settings(), kept));
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains(
            "⬜ Invite **TIDEWATERRRRRRRR** to your guild, then press Accept on the invitation in the log channel\n\
            -# Run `/g invite TIDEWATERRRRRRRR` in the game\n"
        ),
        "{shown}"
    );
}

#[test]
fn the_invite_line_goes_once_the_account_is_in_a_guild() {
    let (mut core, now) = ranked_core_with((settings().with_guild_channel(None), ranked_kept()));
    let shown = top(&open(&mut core, now));
    assert!(!shown.contains("/g invite"), "{shown}");
}

#[test]
fn only_an_admin_gets_the_guild_channel_menu_while_none_is_set() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    let by_admin = open(&mut core, now);
    assert!(
        by_admin.blocks.contains(&Block::Select(Select::Channel {
            id: format!("cfg:{PANEL}:set:discord.guild_channel"),
            placeholder: "Guild channel".into(),
            selected: None,
        })),
        "{by_admin:?}"
    );
    let by_officer = panel_of(&core.handle(
        member_press("open:overview", &[], &[OFFICER_ROLE], false, "t2"),
        now,
    ))
    .clone();
    assert!(
        !top(&by_officer).contains("<Guild channel>"),
        "{by_officer:?}"
    );
    let mut set = core_from(settings());
    set.handle(
        super::feature_permissions::channels(&[(GUILD_CHANNEL.get(), true)]),
        now,
    );
    assert!(!top(&open(&mut set, now)).contains("<Guild channel>"));
}

// The pick on the overview changes the setting as the pick on the Channels page does.
#[test]
fn a_pick_in_the_checklist_sets_the_guild_channel_as_the_channels_page_does() {
    let now = Instant::now();
    let pick = |area: &str| {
        let mut core = core_from(settings().with_guild_channel(None));
        core.handle(
            member_press(&format!("open:{area}"), &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        core.handle(
            panel_press("set:discord.guild_channel", &["777"], "b1"),
            now,
        )
    };
    let from_overview = pick("overview");
    let from_page = pick("channels");
    assert_eq!(from_overview[1..], from_page[1..]);
    assert!(
        from_overview
            .iter()
            .any(|action| matches!(action, Action::SaveSetting(_))),
        "{from_overview:?}"
    );
    // The step is done once Discord says that the bot can view and post in the channel.
    let shown = top(panel_of(&from_overview));
    assert!(
        shown.contains("\n⬜ Guild channel <#777>\n<Guild channel>"),
        "{shown}"
    );
}

fn alerts_and_posts(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Alert { .. } | Action::PostCard { .. }))
        .collect()
}

#[test]
fn the_connection_cards_show_the_online_and_disconnected_marks() {
    let mut core = core_from(settings());
    let now = Instant::now();
    list_marks(&mut core, now);
    core.handle(Event::Connected(Side::Minecraft), now);
    assert_eq!(
        alerts_and_posts(core.handle(Event::Connected(Side::Discord), now)),
        [
            Action::Alert {
                channel: Some(LOG_CHANNEL),
                kind: AlertKind::BackOnline,
                card: titled(
                    "Back online",
                    &format!("{ONLINE} Discord\n{ONLINE} Hypixel"),
                    GREEN,
                    &[]
                ),
            },
            card_to(
                GUILD_CHANNEL,
                Card::new(
                    GREEN,
                    None,
                    vec![format!("{ONLINE} Bridge is online.")],
                    Vec::new()
                )
            ),
        ]
    );
    let offline = alerts_and_posts(core.handle(Event::Disconnected(Side::Minecraft), now));
    assert_eq!(
        offline.last(),
        Some(&card_to(
            GUILD_CHANNEL,
            Card::new(
                RED,
                None,
                vec![format!("{DISCONNECTED} Bridge is offline.")],
                Vec::new()
            )
        )),
        "{offline:?}"
    );
}

#[test]
fn a_rejected_message_gets_the_error_mark() {
    let (mut core, now) = settled_core();
    list_marks(&mut core, now);
    core.handle(discord("Alice", "hi"), now);
    let actions = core.handle(line("You cannot say the same message twice!"), now);
    assert_eq!(
        actions.first(),
        Some(&Action::AddReaction {
            channel: GUILD_CHANNEL,
            message: MESSAGE_ID,
            emoji: ReactionEmoji::Mark(Mark::Error, NonZeroU64::new(ERROR_ID).unwrap()),
        }),
        "{actions:?}"
    );
}

fn card_sections(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .find_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            }
            | Action::EditMessage { card, .. } => Some(card.sections.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{actions:?}"))
}

#[test]
fn a_join_request_shows_the_marks_of_its_facts() {
    let mut core = core_from((
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ));
    let now = Instant::now();
    list_marks(&mut core, now);
    let post = core.handle(line(REQUEST), now);
    let facts = format!("{LINK} Not linked to a Discord account.\n{SUCCESS} Not banned.");
    assert_eq!(
        card_sections(&post),
        [
            format!("## {REQUEST_MARK} Join request\n**Steve** wants to join the guild."),
            facts.clone(),
        ]
    );
    let message = MessageRef {
        channel: OFFICER_CHANNEL,
        message: NonZeroU64::new(70).unwrap(),
    };
    core.handle(posted(&post, Some(message)), now);
    assert_eq!(
        card_sections(&core.handle(line(JOINED), now)),
        [
            format!("## {JOINED_MARK} Join request\n**Steve** joined the guild."),
            facts,
        ]
    );
}

#[test]
fn list_shows_the_online_mark_before_the_online_members() {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ));
    list_marks(&mut core, now);
    let later = read_list(&mut core, four_members(), now);
    let actions = core.handle(slash("list", 9, "t1"), later);
    let [
        Action::Respond {
            response: Response::Card(card),
            ..
        },
    ] = &actions[..]
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card.sections[1],
        format!(
            "### Guild Master\n{ONLINE} TIDEWATERRRRRRRR\n\
             ### Officer\n{ONLINE} Steve\n\
             ### Member\nAlex, Bob"
        )
    );
}

#[test]
fn the_overview_shows_the_disconnected_and_warning_marks() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    list_marks(&mut core, now);
    core.handle(
        bot_access(BotAccess {
            channels: [(GUILD_CHANNEL, true), (OFFICER_CHANNEL, false)].into(),
            manage_roles: true,
            manage_nicknames: true,
            ..BotAccess::default()
        }),
        now,
    );
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let shown = top(&open(&mut core, now));
    assert!(
        shown.contains(&format!(
            "\n{DISCONNECTED} Not connected to Hypixel\n\
            {DISCONNECTED} Guild chat is off: not connected to Hypixel\n"
        )),
        "{shown}"
    );
    assert!(
        shown.ends_with(&format!(
            "**{WARNING} NEEDS ATTENTION**\n\
            ↳ {WARNING} **The officer channel is off** until the bot can view and post in <#43>.\n\
            ---"
        )),
        "{shown}"
    );
}

#[test]
fn the_member_card_shows_the_presence_and_ban_marks() {
    let (mut core, later) = page_open();
    list_marks(&mut core, later);
    assert_eq!(
        facts(&picks(&mut core, STEVE.as_str(), later)),
        format!("## Steve\nRank **Officer**\n{ONLINE} Online now\nLinked to <@7>")
    );
    assert_eq!(
        facts(&picks(&mut core, ALEX.as_str(), later)),
        format!("## Alex\nRank **Member**\n{OFFLINE} Seen <t:1690000000:R>\nNot linked")
    );
    let banned = text(panel_of(&picks(&mut core, BOB.as_str(), later)));
    assert!(
        banned.contains(&format!("{BANNED} **Banned**, ends")),
        "{banned}"
    );
}
