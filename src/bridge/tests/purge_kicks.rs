use super::joining_page::private_text;
use super::members_page::{four_members, list_of, listed};
use super::panel::{panel_of, panel_press, text};
use super::panel_redraws::{other, other_with};
use super::purge::{LONG_AGO, admin_opens, buttons, listed_without_key, stay};
use super::*;

pub(super) const ALEX_KICKED: &str =
    "[MVP+] Alex was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!";
const BOB_KICKED: &str = "Bob was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!";

// Alex and Bob were last seen long ago, so both are on the list.
pub(super) fn reviewed() -> (Core, Instant) {
    let (mut core, later) = listed_without_key(
        (
            stay(Some(30), None),
            Kept {
                ..seen_members(&[(ALEX, "Alex", LONG_AGO), (BOB, "Bob", LONG_AGO)])
            },
        ),
        four_members(),
    );
    core.handle(panel_press("purge:review", &[], "b1"), later);
    (core, later)
}

fn edited_panel(actions: &[Action]) -> &Panel {
    match actions.iter().find_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(panel),
        _ => None,
    }) {
        Some(panel) => panel,
        None => panic!("no edited panel: {actions:?}"),
    }
}

// The audit entry of the purge's kick of Alex or Bob, `at` seconds after the start.
pub(super) fn kick_audit(player: &str, at: u64) -> Action {
    let uuid = if player == "Alex" { ALEX } else { BOB };
    let facts = [
        ("Player", player),
        ("By", "Purge, started by <@7>"),
        ("Reason", "Did not meet the stay conditions"),
    ];
    log_entry("👢", "Member kicked", RED, Some(uuid), &facts, at)
}

pub(super) fn kick_refused(player: &str, reason: &str, at: u64) -> Action {
    let uuid = if player == "Alex" { ALEX } else { BOB };
    let command = format!("/kick {player} Did not meet the stay conditions");
    let facts = [
        ("Command", command.as_str()),
        ("By", "Purge, started by <@7>"),
        ("Reason", reason),
    ];
    log_entry("❌", "Command refused", RED, Some(uuid), &facts, at)
}

#[test]
fn the_kicks_run_one_by_one_after_the_confirmation_each_with_an_audit_entry() {
    let (mut core, now) = reviewed();
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    let panel = panel_of(&actions);
    assert!(
        text(panel).ends_with("Kicking **Alex**… 0 of 2 done."),
        "{}",
        text(panel)
    );
    assert_eq!(
        buttons(panel),
        [
            ("Stop", "cfg:900:purge:stop", Style::Danger),
            ("Back", "cfg:900:area:members_topic", Style::Secondary),
        ]
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!(
            "g kick {ALEX} Did not meet the stay conditions"
        ))]
    );
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(ALEX_KICKED), later);
    assert!(actions.contains(&kick_audit("Alex", 16)), "{actions:?}");
    assert!(
        actions.contains(&card_to(
            GUILD_CHANNEL,
            guild_notifications::notification_text(
                "**[MVP+] Alex** was kicked from the guild by Alice (Discord)!",
                RED
            )
        )),
        "{actions:?}"
    );
    assert!(text(edited_panel(&actions)).ends_with("Kicking **Bob**… 1 of 2 done."));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [Action::SendInGame(format!(
            "g kick {BOB} Did not meet the stay conditions"
        ))]
    );
    let last = later + Duration::from_secs(6);
    let actions = core.handle(line(BOB_KICKED), last);
    assert!(actions.contains(&kick_audit("Bob", 22)), "{actions:?}");
    let panel = edited_panel(&actions);
    assert!(
        text(panel).ends_with("Kicked 2 of 2 members."),
        "{}",
        text(panel)
    );
    assert_eq!(
        buttons(panel),
        [("Back", "cfg:900:purge:done", Style::Secondary)]
    );
    assert!(
        !sends_over_time(&mut core, actions, last)
            .iter()
            .any(|action| matches!(action, Action::SendInGame(text) if text.starts_with("g kick")))
    );
    let back = core.handle(panel_press("purge:done", &[], "b3"), last);
    assert!(
        text(panel_of(&back)).contains("**Find members to purge**"),
        "{}",
        text(panel_of(&back))
    );
}

#[test]
fn stop_ends_the_kicks_after_the_one_that_already_went_out() {
    let (mut core, now) = reviewed();
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    sends_over_time(&mut core, actions, now);
    let later = now + Duration::from_secs(6);
    let stopped = core.handle(panel_press("purge:stop", &[], "b3"), later);
    assert!(
        text(panel_of(&stopped)).ends_with("Stopping after the kick of **Alex**…"),
        "{stopped:?}"
    );
    assert_eq!(
        buttons(panel_of(&stopped)),
        [("Back", "cfg:900:area:members_topic", Style::Secondary)]
    );
    let actions = core.handle(line(ALEX_KICKED), later);
    assert!(actions.contains(&kick_audit("Alex", 16)), "{actions:?}");
    assert!(text(edited_panel(&actions)).ends_with("Stopped. Kicked 1 of 2 members."));
    assert_eq!(sends_over_time(&mut core, actions, later), []);
}

#[test]
fn a_kick_without_an_answer_is_audited_and_the_next_one_follows() {
    let (mut core, now) = reviewed();
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    sends_over_time(&mut core, actions, now);
    let actions = core.handle(Event::Tick, now + Duration::from_secs(11));
    assert!(
        actions.contains(&kick_refused("Alex", "Hypixel did not answer.", 21)),
        "{actions:?}"
    );
    let later = now + Duration::from_secs(12);
    let actions = core.handle(line(BOB_KICKED), later + Duration::from_secs(1));
    let panel = edited_panel(&actions);
    assert_eq!(
        text(panel).rsplit_once("\n").map(|(_, end)| end),
        Some("-# Hypixel did not kick Alex.")
    );
    assert!(text(panel).contains("Kicked 1 of 2 members."));
}

#[test]
fn a_purge_needs_the_connection_to_hypixel() {
    let (mut core, now) = reviewed();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let refused = core.handle(panel_press("purge:kick", &[], "b2"), now);
    assert_eq!(
        private_text(&refused),
        "The bridge is not connected to Hypixel."
    );
    // The bridge can also disconnect while the form is open.
    let refused = core.handle(panel_press("purge:kick_count", &["2"], "b3"), now);
    assert_eq!(
        private_text(&refused),
        "The bridge is not connected to Hypixel."
    );
}

// Kicks answer within seconds, so the panel closes while one waits only at the end of its wait.
#[test]
fn the_kicks_stop_when_their_panel_closes() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  Carl ●  ", &[false, false, false]),
    ]);
    let (mut core, now) = listed_without_key(
        (
            stay(Some(30), None),
            Kept {
                ..seen_members(&[
                    (ALEX, "Alex", LONG_AGO),
                    (BOB, "Bob", LONG_AGO),
                    (CARL, "Carl", LONG_AGO),
                ])
            },
        ),
        list,
    );
    core.handle(panel_press("purge:review", &[], "b1"), now);
    let actions = core.handle(panel_press("purge:kick_count", &["3"], "b2"), now);
    sends_over_time(&mut core, actions, now);
    let closed = now + Duration::from_secs(600);
    let actions = core.handle(Event::Tick, closed);
    assert!(
        actions.contains(&Action::SendInGame(format!(
            "g kick {BOB} Did not meet the stay conditions"
        ))),
        "{actions:?}"
    );
    let later = closed + Duration::from_secs(1);
    let actions = core.handle(line(BOB_KICKED), later);
    assert!(actions.contains(&kick_audit("Bob", 611)), "{actions:?}");
    assert_eq!(sends_over_time(&mut core, actions, later), []);
    let opened = admin_opens(&mut core, later);
    assert!(
        text(panel_of(&opened)).ends_with(
            "Stopped, because the panel closed. Kicked 1 of 3 members.\n\
             -# Hypixel did not kick Alex."
        ),
        "{opened:?}"
    );
}

// The list holds members by UUID, so a kick names the member as the player directory knows
// them when it runs. Alex took the name Alexander after the review.
#[test]
fn a_kick_names_a_member_who_renamed_after_the_review_by_the_new_name() {
    let alex = super::player_links::uuid_for("Alex");
    let (mut core, later) = listed_without_key(
        (
            stay(Some(30), None),
            seen_members(&[(alex, "Alex", LONG_AGO)]),
        ),
        four_members(),
    );
    core.handle(panel_press("purge:review", &[], "b1"), later);
    let demoted = "[MVP+] Alexander was demoted from Officer to Member";
    core.handle(line(demoted), later);
    let body = format!(r#"{{"id":"{alex}","name":"Alexander"}}"#);
    core.handle(fetched(Fetch::UuidOfName("alexander".into()), &body), later);
    let actions = core.handle(panel_press("purge:kick_count", &["1"], "b2"), later);
    assert!(
        text(panel_of(&actions)).ends_with("Kicking **Alexander**… 0 of 1 done."),
        "{}",
        text(panel_of(&actions))
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [Action::SendInGame(format!(
            "g kick {ALEX} Did not meet the stay conditions"
        ))]
    );
}

// Each panel keeps its own list, so a second admin neither sees nor clears the first admin's.
#[test]
fn a_second_panel_on_the_purge_leaves_the_first_panels_list_alone() {
    let (mut core, now) = reviewed();
    let opened = core.handle(other("open:purge", "c1"), now);
    assert!(
        text(panel_of(&opened)).contains("**Find members to purge**"),
        "{}",
        text(panel_of(&opened))
    );
    core.handle(other("purge:cancel", "c2"), now);
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    assert!(
        text(panel_of(&actions)).ends_with("Kicking **Alex**… 0 of 2 done."),
        "{}",
        text(panel_of(&actions))
    );
}

// A closed panel's list is gone, so a later panel's form kicks nobody from it.
#[test]
fn a_closed_panels_list_does_not_come_back() {
    let (mut core, now) = reviewed();
    let later = now + Duration::from_secs(600);
    core.handle(Event::Tick, later);
    let opened = admin_opens(&mut core, later);
    assert!(
        text(panel_of(&opened)).contains("**Find members to purge**"),
        "{}",
        text(panel_of(&opened))
    );
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), later);
    assert!(
        !sends_over_time(&mut core, actions, later)
            .iter()
            .any(|action| matches!(action, Action::SendInGame(text) if text.starts_with("g kick"))),
    );
}

// Two panels can each hold a list, and one purge runs at a time.
#[test]
fn a_second_panels_kick_waits_for_the_running_purge() {
    let (mut core, now) = reviewed();
    core.handle(other("open:purge", "c1"), now);
    core.handle(other("purge:review", "c2"), now);
    core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    for (control, values) in [("purge:kick", &[][..]), ("purge:kick_count", &["2"])] {
        let refused = core.handle(other_with(control, values, "c3"), now);
        assert_eq!(
            private_text(&refused),
            "A purge is running. Stop it or wait for it to end."
        );
    }
}
