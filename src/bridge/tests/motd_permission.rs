use super::feature_permissions::page;
use super::motd::{after, answer_steps, edited, feed, motd_list, officer, open_page, submit};
use super::motd_schedule::{END, START, officer_posts, saved, schedule, wall};
use super::own_permissions::{NO_PERMISSIONS, read_sent};
use super::panel::{PANEL, panel_of, text};
use super::*;

const OFF: &str =
    "⚠️ **MOTD changes are off** until the bridge account's rank has Modify Guild MOTD.";
const HINT: &str = "The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.";
const REFUSAL: &str = "Your guild rank does not have permission to use this!";

fn answer(core: &mut Core, lines: &[&str], now: Instant) -> Vec<Action> {
    let answered = lines
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    without_ends(answered)
}

// The bridge account is in a guild, the read of its permissions lists none, and the guild info
// came.
fn without_motd_permission(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    let listed = feed_online_list(&mut core, now);
    assert!(sends_over_time(&mut core, listed, now).contains(&read_sent()));
    let later = now + Duration::from_secs(6);
    answer(&mut core, &NO_PERMISSIONS, later);
    core.handle(guild_info_packet(), later);
    (core, later)
}

fn section(text: &str, action: &str, label: &str, disabled: bool) -> Block {
    Block::Section {
        text: text.into(),
        button: PanelButton {
            id: format!("cfg:{PANEL}:motd:{action}"),
            label: label.into(),
            style: Style::Secondary,
            disabled,
        },
    }
}

fn buttons_disabled(panel: &Panel, disabled: bool) -> bool {
    let edit = section(
        "**Edit MOTD**\nChanges the guild's MOTD now.",
        "edit",
        "Edit",
        disabled,
    );
    let schedule = section(
        "**Schedule MOTD**\nShows a MOTD for a set time, then puts the old one back.",
        "schedule",
        "Schedule",
        disabled,
    );
    panel.blocks.contains(&edit) && panel.blocks.contains(&schedule)
}

#[test]
fn without_modify_guild_motd_the_page_greys_its_buttons_and_says_why_at_the_top() {
    let (mut core, now) = without_motd_permission(settings());
    open_page(&mut core, now);
    let shown = feed(&mut core, &motd_list(&["Welcome!"]), now);
    let panel = edited(&shown);
    assert_eq!(
        panel.blocks[1],
        Block::Section {
            text: format!("> {OFF} {HINT}"),
            button: PanelButton {
                id: format!("cfg:{PANEL}:check_again:motd"),
                label: "Check again".into(),
                style: Style::Secondary,
                disabled: false,
            },
        },
        "{panel:#?}"
    );
    assert!(buttons_disabled(panel, true), "{panel:#?}");
    assert_eq!(panel.color, YELLOW);
    // Without a scheduled MOTD, nothing waits, so the overview lists no problem.
    let overview = page(&mut core, "overview", now);
    assert!(!overview.contains(OFF), "{overview}");
}

#[test]
fn check_again_turns_the_buttons_back_on_and_reads_the_permissions() {
    let (mut core, now) = without_motd_permission(settings());
    open_page(&mut core, now);
    feed(&mut core, &motd_list(&["Welcome!"]), now);
    let later = after(now, 6);
    let checked = core.handle(officer("check_again:motd", &[], "b1"), later);
    let panel = panel_of(&checked);
    assert!(!text(panel).contains(OFF), "{panel:#?}");
    assert!(buttons_disabled(panel, false), "{panel:#?}");
    assert!(
        sends_over_time(&mut core, checked, later).contains(&read_sent()),
        "the read of the permissions"
    );
    assert_eq!(answer(&mut core, &GUILD_MASTER, after(later, 6)), []);
}

#[test]
fn a_refused_motd_change_turns_motd_changes_off() {
    let (mut core, now) = settled_core();
    submit(&mut core, &["Welcome!"], "Welcome!\nBe nice", now);
    feed(&mut core, &motd_list(&["Welcome!"]), after(now, 1));
    let (sent, actions) = answer_steps(&mut core, &[REFUSAL], after(now, 1));
    assert_eq!(sent, ["g motd add Be nice"]);
    let panel = edited(&actions);
    let shown = text(panel);
    assert!(shown.contains(&format!("> {OFF} {HINT}")), "{shown}");
    assert!(
        shown.contains(&format!(
            "⚠️ These lines didn't save. Hypixel said: {REFUSAL}\n- Line 2: Be nice"
        )),
        "{shown}"
    );
    assert!(buttons_disabled(panel, true), "{panel:#?}");
}

#[test]
fn a_schedule_that_comes_due_without_the_permission_waits_and_officers_hear_why_once() {
    let no_end = MotdSchedule {
        end: None,
        ..schedule(None)
    };
    let (mut core, now) = without_motd_permission(Kept {
        motd_schedule: Some(no_end),
        ..Kept::default()
    });
    let start = wall(now, START);
    let due = core.handle(Event::Tick, start);
    assert_eq!(
        officer_posts(&due),
        [
            "The scheduled MOTD didn't start at <t:1700002800:f>, because the bridge account's rank doesn't have the Modify Guild MOTD permission. It starts once the rank has it."
        ]
    );
    assert_eq!(saved(&due), Vec::<&Option<MotdSchedule>>::new());
    assert_eq!(sends_over_time(&mut core, due, start), []);
    let later = core.handle(Event::Tick, start + Duration::from_secs(60));
    assert_eq!(officer_posts(&later), Vec::<String>::new());
    // A day after the read, the bridge tries the permission again.
    let retry = start + Duration::from_secs(86_400);
    let tried = core.handle(Event::Tick, retry);
    assert_eq!(sends(tried), [Action::SendInGame("g motd list".into())]);
}

#[test]
fn a_schedule_whose_end_passes_without_the_permission_ends_and_officers_hear_why() {
    let (mut core, now) = without_motd_permission(Kept {
        motd_schedule: Some(schedule(None)),
        ..Kept::default()
    });
    let end = wall(now, END);
    let actions = core.handle(Event::Tick, end);
    assert_eq!(saved(&actions), [&None]);
    assert_eq!(
        officer_posts(&actions),
        [
            "The scheduled MOTD from <t:1700002800:f> to <t:1700006400:f> didn't start, because the bridge account's rank doesn't have the Modify Guild MOTD permission."
        ]
    );
}

#[test]
fn a_refused_start_keeps_the_schedule_waiting_for_the_permission() {
    let (mut core, now) = settled_core_with(Kept {
        motd_schedule: Some(schedule(None)),
        ..Kept::default()
    });
    let start = wall(now, START);
    let read = core.handle(Event::Tick, start);
    assert_eq!(sends(read), [Action::SendInGame("g motd list".into())]);
    feed(&mut core, &motd_list(&["Welcome!"]), start);
    let (sent, actions) = answer_steps(&mut core, &[REFUSAL], start);
    assert_eq!(sent, ["g motd set 1 Event at 11!"]);
    assert_eq!(saved(&actions), Vec::<&Option<MotdSchedule>>::new());
    assert_eq!(sends_over_time(&mut core, vec![], after(start, 10)), []);
    let overview = page(&mut core, "overview", after(start, 10));
    assert!(overview.contains(&format!("↳ {OFF}")), "{overview}");
}
