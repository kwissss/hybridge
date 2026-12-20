use super::panel::{input, panel_of, text};
use super::*;

// A panel message from an older build keeps controls whose names this build no longer has,
// such as a renamed setting or page. Such a control answers as a panel after a restart does.
#[test]
fn a_control_that_this_build_does_not_know_shows_the_closed_panel() {
    for control in [
        "cfg:900:set:relay.chat_style",
        "cfg:900:toggle:relay.gone",
        "cfg:900:gone_page:edit",
        "cfg:900:check_again:gone_page",
        "cfg:900:new_verb:chat_look",
        "cfg:not_a_panel:area:chat_look",
    ] {
        let (mut core, now) = ready_core();
        let actions = core.handle(input(control, &["card"], &[ADMIN_ROLE], false, "t2"), now);
        assert_eq!(
            text(panel_of(&actions)),
            "### Settings panel closed\nNothing changed.",
            "{control}"
        );
    }
}

// Discord shows "This interaction failed" under a press that gets no answer within 3 seconds.
// A press or form that nothing answers ends the wait and leaves its message as it is.
#[test]
fn a_press_or_form_that_nothing_answers_leaves_its_message_as_it_is() {
    let interaction = Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: "b1".into(),
    };
    let press = Event::Press(Press {
        interaction: interaction.clone(),
        kind: PressKind::Control,
        control: "gone:1".into(),
        values: Vec::new(),
        user: NonZeroU64::new(8).unwrap(),
        name: "Bob".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    });
    let form = Event::Press(Press {
        interaction: interaction.clone(),
        kind: PressKind::Form,
        control: "gone:1".into(),
        values: vec!["x".into()],
        user: NonZeroU64::new(8).unwrap(),
        name: "Bob".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    });
    for event in [press, form] {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(event, now),
            [Action::Respond {
                interaction: interaction.clone(),
                response: Response::Unchanged,
            }]
        );
    }
}
