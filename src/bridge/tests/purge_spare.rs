use super::joining_page::private_text;
use super::panel::{panel_of, panel_press, text};
use super::panel_lists::purge_list;
use super::purge_kicks::reviewed;
use super::*;

pub(super) fn kicks(actions: &[Action]) -> Vec<&str> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) if line.starts_with("g kick") => Some(line.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_kick_button_asks_for_the_number_of_members_first() {
    let (mut core, now) = reviewed();
    assert_eq!(
        core.handle(panel_press("purge:kick", &[], "b2"), now),
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b2".into(),
            },
            response: PanelResponse::Form {
                id: "cfg:900:purge:kick_count".into(),
                title: "Kick 2 members".into(),
                fields: vec![FormField {
                    label: "How many members to kick".into(),
                    value: String::new(),
                    long: false,
                    max_length: 4,
                    required: true,
                }],
            },
        }]
    );
}

#[test]
fn a_wrong_number_starts_nothing_and_the_right_one_starts_the_purge() {
    let (mut core, now) = reviewed();
    for wrong in ["1", "3", "0", "two", ""] {
        let refused = core.handle(panel_press("purge:kick_count", &[wrong], "b2"), now);
        assert_eq!(
            private_text(&refused),
            "Wrong number, so nobody was kicked. Press the Kick button to try again.",
            "{wrong}"
        );
        assert!(kicks(&sends_over_time(&mut core, refused, now)).is_empty());
    }
    let started = core.handle(panel_press("purge:kick_count", &[" 2 "], "b3"), now);
    assert!(
        text(panel_of(&started)).ends_with("Kicking **Alex**… 0 of 2 done."),
        "{started:?}"
    );
    assert_eq!(
        kicks(&sends_over_time(&mut core, started, now)),
        [format!("g kick {ALEX} Did not meet the stay conditions")]
    );
}

// The admin's pick in the menu of the shown page, which holds every spared member of the page.
fn spare(core: &mut Core, page: usize, members: &[PlayerUuid], now: Instant) -> Panel {
    let members: Vec<&str> = members.iter().map(|uuid| uuid.as_str()).collect();
    let control = format!("purge:spare:{page}");
    panel_of(&core.handle(panel_press(&control, &members, "b2"), now)).clone()
}

// The menu's ID, the names in it, and the members whom it shows as picked.
fn menu(panel: &Panel) -> (&str, Vec<&str>, Vec<&str>) {
    panel
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Select(Select::Choices {
                id,
                options,
                selected,
                ..
            }) => Some((
                id.as_str(),
                options.iter().map(|(label, _)| label.as_str()).collect(),
                selected.iter().map(String::as_str).collect(),
            )),
            _ => None,
        })
        .expect("a menu of members to spare")
}

// The label of the Kick button and whether it is off.
fn kick_button(panel: &Panel) -> (&str, bool) {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
            _ => None,
        })
        .flatten()
        .find(|button| button.id == "cfg:900:purge:kick")
        .map(|button| (button.label.as_str(), button.disabled))
        .expect("a Kick button")
}

#[test]
fn a_spared_member_stays_on_the_list_and_is_not_kicked() {
    let (mut core, now) = reviewed();
    let panel = spare(&mut core, 1, &[ALEX], now);
    assert!(
        text(&panel).contains(
            "**2 members fail the stay conditions.** Check the list first.\n\
             **Spared** · Alex · Member · seen <t:1690000000:R>\n\
             Bob · Member · seen <t:1690000000:R>"
        ),
        "{}",
        text(&panel)
    );
    assert_eq!(
        menu(&panel),
        (
            "cfg:900:purge:spare:1",
            vec!["Alex", "Bob"],
            vec![ALEX.as_str()]
        )
    );
    assert_eq!(kick_button(&panel), ("Kick 1 member", false));
    let refused = core.handle(panel_press("purge:kick_count", &["2"], "b3"), now);
    assert!(private_text(&refused).starts_with("Wrong number"));
    let started = core.handle(panel_press("purge:kick_count", &["1"], "b4"), now);
    assert!(
        text(panel_of(&started)).ends_with("Kicking **Bob**… 0 of 1 done."),
        "{started:?}"
    );
    let mut sent = sends_over_time(&mut core, started, now);
    let later = now + Duration::from_secs(6);
    let kicked = "Bob was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!";
    let ended = core.handle(line(kicked), later);
    sent.extend(sends_over_time(&mut core, ended, later));
    assert_eq!(
        kicks(&sent),
        [format!("g kick {BOB} Did not meet the stay conditions")]
    );
}

#[test]
fn a_spared_member_can_be_put_back() {
    let (mut core, now) = reviewed();
    spare(&mut core, 1, &[ALEX, BOB], now);
    let panel = spare(&mut core, 1, &[BOB], now);
    assert_eq!(menu(&panel).2, [BOB.as_str()]);
    let panel = spare(&mut core, 1, &[], now);
    assert_eq!(menu(&panel).2, Vec::<&str>::new());
    assert!(!text(&panel).contains("Spared"), "{}", text(&panel));
    assert_eq!(kick_button(&panel), ("Kick 2 members", false));
}

#[test]
fn the_kick_button_is_off_when_every_member_is_spared() {
    let (mut core, now) = reviewed();
    let panel = spare(&mut core, 1, &[ALEX, BOB], now);
    assert_eq!(kick_button(&panel), ("Kick 0 members", true));
    // A form that was open before the last pick can still come in.
    let refused = core.handle(panel_press("purge:kick_count", &["0"], "b3"), now);
    assert!(private_text(&refused).starts_with("Wrong number"));
}

#[test]
fn a_new_review_starts_with_nobody_spared() {
    let (mut core, now) = reviewed();
    spare(&mut core, 1, &[ALEX], now);
    core.handle(panel_press("purge:cancel", &[], "b3"), now);
    let actions = core.handle(panel_press("purge:review", &[], "b4"), now);
    let panel = panel_of(&actions);
    assert_eq!(menu(panel).2, Vec::<&str>::new());
    assert_eq!(kick_button(panel), ("Kick 2 members", false));
}

// A pick can come in after a press of Next, so the menu's ID names its page.
#[test]
fn the_choice_survives_a_change_of_page_and_a_late_pick_changes_only_its_own_page() {
    let (mut core, now, first) = purge_list(30);
    let player = |n: u32| player_uuid(&format!("{n:032x}"));
    assert_eq!(menu(&first).1.len(), 20);
    spare(&mut core, 1, &[player(1), player(2)], now);
    let turned = core.handle(panel_press("purge:next", &[], "b3"), now);
    let second = panel_of(&turned);
    assert_eq!(menu(second).0, "cfg:900:purge:spare:2");
    assert_eq!(menu(second).1.first(), Some(&"Player_21"));
    assert_eq!(menu(second).2, Vec::<&str>::new());
    assert_eq!(kick_button(second), ("Kick 28 members", false));
    spare(&mut core, 2, &[player(30)], now);
    let late = spare(&mut core, 1, &[player(2)], now);
    assert_eq!(menu(&late).2, [player(30).as_str()]);
    assert_eq!(kick_button(&late), ("Kick 28 members", false));
    let turned = core.handle(panel_press("purge:prev", &[], "b4"), now);
    let first = panel_of(&turned);
    assert_eq!(menu(first).2, [player(2).as_str()]);
    assert!(
        text(first).contains("**Spared** · Player\\_02 · Member"),
        "{}",
        text(first)
    );
}

#[test]
fn a_pick_that_fits_no_member_or_page_changes_nothing() {
    let (mut core, now) = reviewed();
    for control in ["purge:spare:0", "purge:spare:9", "purge:spare:x"] {
        let actions = core.handle(panel_press(control, &[ALEX.as_str()], "b2"), now);
        assert_eq!(kick_button(panel_of(&actions)), ("Kick 2 members", false));
    }
    let panel = spare(&mut core, 1, &[CARL], now);
    assert_eq!(kick_button(&panel), ("Kick 2 members", false));
}
