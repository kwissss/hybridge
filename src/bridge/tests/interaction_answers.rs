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
