use super::auto_link_notices::{NOTICE, forcelink_steve};
use super::auto_links::{core_with_auto_link, link, press};
use super::*;

const NOTICE_REPLY: MessageRef = MessageRef {
    channel: GUILD_CHANNEL,
    message: NonZeroU64::new(1001).unwrap(),
};
const CHANGED: &str = "Your link changed. You're linked to Steve now. Run /unlink to remove it.";
const GONE: &str = "You aren't linked any more. Run /link to link your account.";

// Discord keeps the buttons over a restart, so their IDs stay as they are here.
fn control(action: &str) -> String {
    format!("link-notice:{action}:9:{POLARBLUNK}")
}

pub(super) fn notice_button(action: &str, label: &str, style: Style) -> PanelButton {
    PanelButton {
        id: control(action),
        label: label.into(),
        style,
        disabled: false,
    }
}

fn press_notice(core: &mut Core, action: &str, user: u64, now: Instant) -> Vec<Action> {
    let mut event = press(&control(action), user);
    if let Event::Press(press) = &mut event {
        press.message = Some(NOTICE_REPLY);
    }
    core.handle(event, now)
}

// The member is linked to PolarBlunk by auto-link and got the notice.
fn noticed() -> (Core, Instant) {
    let (mut core, now) = core_with_auto_link();
    core.handle(discord("Alice", "hi"), now);
    (core, now)
}

fn link_changed() -> (Core, Instant) {
    let (mut core, now) = noticed();
    core.handle(forcelink_steve(), now);
    (core, now)
}

fn link_gone() -> (Core, Instant) {
    let (mut core, now) = noticed();
    core.handle(slash("unlink", 9, "t1"), now);
    (core, now)
}

fn delete_reply() -> Action {
    Action::DeleteMessage {
        message: NOTICE_REPLY,
    }
}

fn private(title: &str, text: &str, color: u32) -> Action {
    reply("b1", answer(title, text, color), true)
}

fn replaced(title: &str, text: &str, color: u32) -> Action {
    Action::Respond {
        interaction: interaction("b1"),
        response: Response::UpdateCard(answer(title, text, color)),
    }
}

fn private_notice() -> Action {
    Action::PanelRespond {
        interaction: interaction("b1"),
        response: PanelResponse::Private(Panel {
            color: GREEN,
            blocks: vec![
                Block::Text(NOTICE.into()),
                Block::Buttons(vec![
                    notice_button("keep", "Keep link", Style::Success),
                    notice_button("unlink", "Unlink", Style::Secondary),
                ]),
            ],
        }),
    }
}

#[test]
fn show_gives_the_member_the_notice_in_private_and_deletes_the_reply() {
    let (mut core, now) = noticed();
    assert_eq!(
        press_notice(&mut core, "show", 9, now),
        [private_notice(), delete_reply()]
    );
}

#[test]
fn another_member_can_use_no_button_of_the_notice() {
    for action in ["show", "keep", "unlink"] {
        let (mut core, now) = noticed();
        assert_eq!(
            press_notice(&mut core, action, 8, now),
            [private(
                "Link",
                "This button is for <@9>. Run /link to see your own link.",
                RED
            )],
            "{action}"
        );
    }
}

#[test]
fn show_after_the_link_changed_or_went_says_so_and_deletes_the_reply() {
    for ((mut core, now), text) in [(link_changed(), CHANGED), (link_gone(), GONE)] {
        assert_eq!(
            press_notice(&mut core, "show", 9, now),
            [private("Link", text, RED), delete_reply()]
        );
    }
}

#[test]
fn show_deletes_no_reply_where_the_bot_lost_the_channel() {
    let (mut core, now) = noticed();
    let lost = BotAccess {
        channels: [(GUILD_CHANNEL, false)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, lost), now);
    assert_eq!(press_notice(&mut core, "show", 9, now), [private_notice()]);
}

#[test]
fn keep_link_keeps_the_link_and_closes_the_notice() {
    let (mut core, now) = noticed();
    assert_eq!(
        press_notice(&mut core, "keep", 9, now),
        [replaced("Link", "The link to PolarBlunk stays.", GREEN)]
    );
}

#[test]
fn an_outdated_notice_changes_no_link() {
    for action in ["keep", "unlink"] {
        for ((mut core, now), text) in [(link_changed(), CHANGED), (link_gone(), GONE)] {
            assert_eq!(
                press_notice(&mut core, action, 9, now),
                [replaced("Link", text, RED)],
                "{action}"
            );
        }
    }
}

// A new core holds only the kept link, as after a restart.
#[test]
fn unlink_removes_the_link_and_closes_the_notice_also_after_a_restart() {
    let restarted = connected_core_with((
        settings(),
        Kept {
            links: vec![link(9, "PolarBlunk")],
            player_names: super::auto_links::directory_knows(&["PolarBlunk"]),
            ..Kept::default()
        },
    ));
    for (mut core, now) in [noticed(), restarted] {
        let actions = press_notice(&mut core, "unlink", 9, now);
        assert_eq!(
            actions.first(),
            Some(&replaced(
                "Unlink",
                "The link to PolarBlunk is removed.",
                GREEN
            ))
        );
        assert!(
            actions.contains(&Action::Save(Part::Links(Vec::new()))),
            "{actions:?}"
        );
    }
}
