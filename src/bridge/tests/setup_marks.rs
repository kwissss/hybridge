use super::head_emojis::listed;
use super::panel::{PANEL, member_press, open, panel_of, panel_press};
use super::setup::top;
use super::*;

// Full emoji IDs, which the test helpers keep as they are.
const DONE_ID: u64 = 7_000_001;
const TODO_ID: u64 = 7_000_002;
const NEXT_ID: u64 = 7_000_003;
const DONE: &str = "<:setup_done:7000001>";
const TODO: &str = "<:setup_todo:7000002>";
const NEXT: &str = "<:setup_next:7000003>";

pub(super) fn marks_listed() -> Event {
    listed(&[
        ("setup_done", DONE_ID),
        ("setup_todo", TODO_ID),
        ("setup_next", NEXT_ID),
    ])
}

fn uploads(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::UploadSetupMark(_)))
        .collect()
}

fn uploaded(mark: SetupMark, id: Option<u64>) -> Event {
    Event::SetupMarkUploaded {
        mark,
        emoji: id.map(|id| NonZeroU64::new(id).unwrap()),
    }
}

// A fresh install, whose panel Manage Server opens as an admin's.
fn fresh_core() -> Core {
    core_from(Settings::default())
}

fn manager_opens(core: &mut Core, now: Instant) -> Panel {
    panel_of(&core.handle(member_press("open:overview", &[], &[], true, "t1"), now)).clone()
}

#[test]
fn the_marks_that_the_app_lacks_are_uploaded_once_at_the_start() {
    let mut core = fresh_core();
    let now = Instant::now();
    let actions = core.handle(listed(&[("logo", 1), ("setup_done", DONE_ID)]), now);
    assert_eq!(
        uploads(&actions),
        [
            &Action::UploadSetupMark(SetupMark::ToDo),
            &Action::UploadSetupMark(SetupMark::Next),
        ]
    );
    let mut again = fresh_core();
    assert_eq!(
        uploads(&again.handle(marks_listed(), now)),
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
        -# In the game, run `/g invite` with the name of the bridge account\n\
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
    core.handle(marks_listed(), now);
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
            -# In the game, run `/g invite` with the name of the bridge account\n\
            {DONE} Guild channel <#42>\n\
            ---"
        )
    );
}

#[test]
fn recommended_items_never_get_the_next_mark() {
    let mut core = fresh_core();
    let now = Instant::now();
    core.handle(marks_listed(), now);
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
    core.handle(
        listed(&[("setup_done", DONE_ID), ("setup_todo", TODO_ID)]),
        now,
    );
    let shown = top(&manager_opens(&mut core, now));
    assert!(
        shown.contains("\n⬜ Log in with the bridge account\n"),
        "{shown}"
    );
    let actions = core.handle(uploaded(SetupMark::Next, Some(NEXT_ID)), now);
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
    core.handle(
        listed(&[("setup_done", DONE_ID), ("setup_todo", TODO_ID)]),
        now,
    );
    core.handle(uploaded(SetupMark::Next, None), now);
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
            -# In the game, run `/g invite TIDEWATERRRRRRRR`\n"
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
            -# In the game, run `/g invite TIDEWATERRRRRRRR`\n"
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
    let shown = top(panel_of(&from_overview));
    assert!(shown.contains("\n✅ Guild channel <#777>\n"), "{shown}");
    assert!(!shown.contains("<Guild channel>"), "{shown}");
}

// Discord's limit counts every emoji of the app, and only a head makes room for a head.
#[test]
fn a_head_never_takes_the_place_of_a_mark() {
    let others: Vec<String> = (0..1995).map(|n| format!("logo{n}")).collect();
    let mut emojis: Vec<(&str, u64)> = others
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), 1000 + n as u64))
        .collect();
    emojis.extend([(ALEX.as_str(), 1), (BOB.as_str(), 2)]);
    let start = (
        settings().with_login_notices(LoginNotices::On),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    );
    let (mut core, now) = ready_core_with(start);
    core.handle(listed(&emojis), now);
    for (mark, id) in [
        (SetupMark::Done, DONE_ID),
        (SetupMark::ToDo, TODO_ID),
        (SetupMark::Next, NEXT_ID),
    ] {
        core.handle(uploaded(mark, Some(id)), now);
    }
    let actions = core.handle(line("Guild > Steve joined."), now);
    let heads: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::UploadHeadEmoji { .. }))
        .collect();
    let [Action::UploadHeadEmoji { replaces, .. }] = heads[..] else {
        panic!("{actions:?}");
    };
    let replaced = replaces.map(NonZeroU64::get);
    assert!(
        replaced.is_some_and(|id| ![DONE_ID, TODO_ID, NEXT_ID].contains(&id)),
        "{replaced:?}"
    );
}
