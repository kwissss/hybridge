// What officers and admins can do before an admin confirms the other guild.
use super::moderation::{self, officer_slash, submit};
use super::motd::motd_list;
use super::motd_schedule::{END, START, officer_posts, schedule};
use super::old_name_roles::NOTHING;
use super::other_guild::{
    CONFIRM, World, changes, confirmed, cut, moved, other_guild, press, sent,
};
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::LONG_AGO;
use super::roles::synced_settings;
use super::*;

pub(super) const MUST_CONFIRM: &str = "The bridge account is in another guild now. An admin must confirm it on the first page of /config.";

pub(super) const NOT_WHOLE: &str =
    "Hybridge couldn't read the whole member list of the guild yet. Try again in a minute.";

// The event of an officer, from an admin who is no member of a guild.
pub(super) fn by_admin(event: Event) -> Event {
    let (user, roles) = (
        NonZeroU64::new(5).unwrap(),
        vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
    );
    match event {
        Event::SlashCommand(slash) => Event::SlashCommand(SlashCommand {
            user,
            roles,
            ..slash
        }),
        Event::Press(press) => Event::Press(Press {
            user,
            roles,
            ..press
        }),
        other => other,
    }
}

// The private answers of a press or a command, as text.
pub(super) fn answers(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            }
            | Action::EditResponse { card, .. } => Some(card_text(card)),
            _ => None,
        })
        .collect()
}

pub(super) fn runs(world: &mut World, name: &str, arguments: &[&str]) -> Vec<Action> {
    let mut actions = world.handle(by_admin(officer_slash(name, arguments, "t1")));
    actions.extend(world.wait(3));
    actions
}

#[test]
fn a_command_that_changes_the_guild_waits_for_the_confirmation() {
    let cases: [(&str, &[&str], &str); 8] = [
        ("setrank", &["Carl", "Officer"], "g setrank "),
        ("promote", &["Dave"], "g promote "),
        ("demote", &["Carl"], "g demote "),
        ("mute", &["Carl", "1h"], "g mute "),
        ("unmute", &["Carl"], "g unmute "),
        ("accept", &["Carl"], "g accept "),
        ("invite", &["Steve"], "g invite "),
        ("slow", &[], "g slow"),
    ];
    for (index, (name, arguments, line)) in cases.into_iter().enumerate() {
        let mut world = World::new(&format!("other-guild-command-{index}"));
        moved(&mut world);
        let refused = runs(&mut world, name, arguments);
        assert_eq!(
            answers(&refused),
            [format!("❌\u{2002}{MUST_CONFIRM}")],
            "{name}"
        );
        assert_eq!(sent(&refused), NOTHING, "{name}");
        confirmed(&mut world);
        let actions = runs(&mut world, name, arguments);
        assert!(
            sent(&actions).iter().any(|sent| sent.starts_with(line)),
            "{name}: {actions:?}"
        );
    }
}

// The admin confirms the question and types the name.
pub(super) fn checked(world: &mut World, name: &str) -> Vec<Action> {
    let mut actions = world.handle(by_admin(moderation::press("confirm:600", "b1")));
    actions.extend(world.handle(by_admin(submit(name))));
    actions.extend(world.wait(3));
    actions
}

#[test]
fn a_kick_waits_for_the_confirmation_and_a_leave_does_not() {
    let mut world = World::new("other-guild-kick");
    moved(&mut world);
    let refused = runs(&mut world, "kick", &["Carl", "Spam"]);
    assert_eq!(answers(&refused), [format!("❌\u{2002}{MUST_CONFIRM}")]);
    assert_eq!(sent(&refused), NOTHING);
    confirmed(&mut world);
    runs(&mut world, "kick", &["Carl", "Spam"]);
    let kicked = checked(&mut world, "Carl");
    assert_eq!(sent(&kicked), [format!("g kick {CARL} Spam")]);

    let mut world = World::new("other-guild-leave");
    moved(&mut world);
    runs(&mut world, "leave", &[]);
    assert_eq!(sent(&checked(&mut world, "MyGuild")), ["g leave"]);
}

pub(super) fn opens(world: &mut World, page: &str, events: Vec<Event>) -> Vec<Action> {
    let open = member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1");
    let mut actions = world.handle(open);
    actions.extend(world.wait(3));
    for event in events {
        actions.extend(world.handle(event));
    }
    actions
}

fn shown_motd(lines: &[&str]) -> Vec<Event> {
    motd_list(lines).iter().map(|text| line(text)).collect()
}

#[test]
fn a_change_of_the_motd_waits_for_the_confirmation() {
    let mut world = World::new("other-guild-motd");
    moved(&mut world);
    opens(&mut world, "motd", shown_motd(&["Welcome!"]));
    let page = world.handle(panel_press("area:motd", &[], "b0"));
    let page = text(panel_of(&page));
    let off = "**MOTD changes are off** until an admin confirms the bridge account's new guild.";
    assert!(page.contains(off), "{page}");
    assert!(!page.contains("Modify Guild MOTD"), "{page}");
    for (control, values) in [
        ("motd:edit", &[][..]),
        ("motd:save", &["Hello!"]),
        ("motd:schedule", &[]),
        ("motd:preview", &["Event!", "2030-01-01 18:00", ""]),
    ] {
        let mut actions = world.handle(panel_press(control, values, "b1"));
        actions.extend(world.wait(3));
        assert_eq!(answers(&actions), [MUST_CONFIRM], "{control}");
        assert_eq!(sent(&actions), NOTHING, "{control}");
    }
    confirmed(&mut world);
    opens(&mut world, "motd", shown_motd(&["Welcome!"]));
    world.handle(panel_press("motd:edit", &[], "b1"));
    let mut actions = world.handle(panel_press("motd:save", &["Hello!"], "f1"));
    actions.extend(world.wait(2));
    for event in shown_motd(&["Welcome!"]) {
        actions.extend(world.handle(event));
    }
    assert_eq!(sent(&actions), ["g motd list", "g motd set 1 Hello!"]);
}

fn event_motd() -> Part {
    Part::MotdSchedule(Some(schedule(None)))
}

#[test]
fn a_scheduled_motd_starts_only_after_the_confirmation() {
    let settings = synced_settings().0;
    let mut world = World::keeping(settings.clone(), vec![event_motd()], "other-guild-schedule");
    moved(&mut world);
    world.now += Duration::from_secs(START - 1_700_000_000);
    let actions = world.wait(3);
    assert_eq!(sent(&actions), NOTHING);
    assert_eq!(officer_posts(&actions), NOTHING);
    let mut actions = confirmed(&mut world);
    actions.extend(world.wait(3));
    assert!(sent(&actions).contains(&"g motd list"), "{actions:?}");

    let mut world = World::keeping(settings, vec![event_motd()], "other-guild-missed-schedule");
    moved(&mut world);
    world.now += Duration::from_secs(END - 1_700_000_000);
    assert_eq!(
        officer_posts(&world.wait(3)),
        [
            "The scheduled MOTD from <t:1700002800:f> to <t:1700006400:f> didn't start, because the bridge account was in another guild."
        ]
    );
}

// Alex and Bob were last seen long ago.
fn purge_world(name: &str) -> World {
    let settings = synced_settings().0.with_last_seen_days(Some(30));
    let seen = |uuid| Seen {
        uuid,
        at: unix_time(LONG_AGO),
    };
    let last_seen = Part::LastSeen(changes(vec![seen(ALEX), seen(BOB)]));
    World::keeping(settings.with_lookups(false), vec![last_seen], name)
}

#[test]
fn a_purge_starts_only_after_the_confirmation() {
    let mut world = purge_world("other-guild-purge");
    moved(&mut world);
    opens(&mut world, "purge", vec![]);
    let actions = world.handle(panel_press("purge:review", &[], "b1"));
    assert_eq!(answers(&actions), [MUST_CONFIRM]);
}

#[test]
fn a_purge_stops_when_the_account_moves_to_another_guild() {
    let mut world = purge_world("other-guild-running-purge");
    opens(&mut world, "purge", vec![]);
    world.handle(panel_press("purge:review", &[], "b1"));
    let mut kicked = world.handle(panel_press("purge:kick_count", &["2"], "b2"));
    kicked.extend(world.wait(2));
    assert_eq!(sent(&kicked).len(), 1, "{kicked:?}");
    let mut actions = moved(&mut world);
    actions.extend(world.wait(15));
    assert!(
        !sent(&actions)
            .iter()
            .any(|line| line.starts_with("g kick ")),
        "{actions:?}"
    );
    let page = actions.iter().rev().find_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(text(panel)),
        _ => None,
    });
    let page = page.expect("the page shows the end of the purge");
    // The kick that was on its way ended before the list of the other guild came.
    let why = "Stopped, because Hybridge doesn't know which guild the bridge account is in.";
    assert!(page.contains(why), "{page}");
}

// The purge would go by the members of the old guild.
#[test]
fn a_purge_waits_for_a_whole_list_of_the_confirmed_guild() {
    let mut world = purge_world("other-guild-cut-purge");
    opens(&mut world, "purge", super::members_page::four_members());
    world.handle(panel_press("purge:review", &[], "b1"));
    moved(&mut world);
    world.handle(press(CONFIRM, ADMIN_ROLE));
    world.list(cut(other_guild()));
    let actions = world.handle(panel_press("purge:kick_count", &["2"], "b2"));
    assert_eq!(sent(&actions), NOTHING);
    let page = text(panel_of(&actions));
    let why = "Stopped, because Hybridge can't read the whole member list of the guild.";
    assert!(page.contains(why), "{page}");
    world.handle(panel_press("purge:done", &[], "b3"));
    let actions = world.handle(panel_press("purge:review", &[], "b4"));
    assert_eq!(answers(&actions), [NOT_WHOLE]);
}

#[test]
fn a_purge_review_after_a_login_waits_for_the_member_list() {
    let mut world = purge_world("other-guild-login-purge");
    opens(&mut world, "purge", super::members_page::four_members());
    world.reconnect();
    let actions = world.handle(panel_press("purge:review", &[], "b1"));
    let why = "Hybridge is checking which guild the bridge account is in. Try again in a minute.";
    assert_eq!(answers(&actions), [why]);
}

fn officer_ranks() -> Part {
    Part::RolePermissions(ranked_kept().role_permissions)
}

#[test]
fn a_command_that_waits_for_the_held_list_gets_an_answer() {
    let settings = synced_settings().0;
    let mut world = World::keeping(settings, vec![officer_ranks()], "other-guild-waits").restart();
    let command = officer_slash("setrank", &["Alex", "Member"], "t1");
    let asked = world.handle(command);
    assert_eq!(answers(&asked), NOTHING);
    let listed = world.list(other_guild());
    assert_eq!(
        answers(&listed),
        ["❌\u{2002}The bridge couldn't read the member list. Try again in a minute."]
    );
    assert_eq!(sent(&listed)[..2], ["g mypermissions", "g info"]);
}

#[test]
fn a_command_that_waits_to_go_out_fails_once_the_list_is_held() {
    let mut world = World::new("other-guild-queued").restart();
    let mute = |player: &str, token| by_admin(officer_slash("mute", &[player, "1h"], token));
    world.handle(mute("Carl", "t1"));
    world.handle(mute("Dave", "t2"));
    let mut actions = Vec::new();
    for event in other_guild() {
        actions.extend(world.handle(event));
    }
    actions.extend(world.wait(3));
    assert!(
        !sent(&actions)
            .iter()
            .any(|line| line.starts_with("g mute ")),
        "{actions:?}"
    );
    assert_eq!(
        answers(&actions),
        [(); 2].map(|()| format!("❌\u{2002}{MUST_CONFIRM}"))
    );
}

pub(super) fn overview(world: &mut World, role: u64) -> Panel {
    let open = member_press("open:overview", &[], &[role], false, "t9");
    panel_of(&world.handle(open)).clone()
}

#[test]
fn the_overview_shows_the_question_and_its_button_to_admins() {
    let mut world = World::new("other-guild-overview");
    let problem = "**The bridge account is in another guild:** MyGuild. An admin must confirm that it replaces Quiet Harbor Lanterns.";
    let button = PanelButton {
        id: CONFIRM.into(),
        label: "Confirm guild".into(),
        style: Style::Danger,
        disabled: false,
    };
    let buttons = |panel: &Panel| {
        let of_block = |block: &Block| match block {
            Block::Section { button, .. } => Some(button.clone()),
            _ => None,
        };
        Vec::from_iter(panel.blocks.iter().filter_map(of_block))
    };
    assert!(!text(&overview(&mut world, ADMIN_ROLE)).contains(problem));
    moved(&mut world);
    for (role, has_button) in [(ADMIN_ROLE, true), (OFFICER_ROLE, false)] {
        let shown = overview(&mut world, role);
        assert!(text(&shown).contains(problem), "{}", text(&shown));
        assert_eq!(buttons(&shown).contains(&button), has_button, "{role}");
    }
    confirmed(&mut world);
    let shown = overview(&mut world, ADMIN_ROLE);
    assert!(!text(&shown).contains(problem), "{}", text(&shown));
    assert!(!buttons(&shown).contains(&button));
}

#[test]
fn the_overview_shows_the_question_and_a_mute_of_the_bridge_account() {
    let mut world = World::new("other-guild-muted");
    moved(&mut world);
    world.line("Your mute will expire in 6d 23h 59m");
    let shown = text(&overview(&mut world, ADMIN_ROLE));
    let problems = "↳ ⚠️ **The bridge account is in another guild:** MyGuild. An admin must confirm that it replaces Quiet Harbor Lanterns.\n\
        ↳ ⚠️ **The bridge account is muted,** so Discord messages don't reach the game.";
    assert!(shown.contains(problems), "{shown}");
}
