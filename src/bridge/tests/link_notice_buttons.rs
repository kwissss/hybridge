use super::link_notices::{core_with_link_notice, forcelink_steve, notice_card};
use super::player_links::{link, press};
use super::*;

const NOTICE_REPLY: MessageRef = MessageRef {
    channel: GUILD_CHANNEL,
    message: NonZeroU64::new(1001).unwrap(),
};
const CHANGED: &str = "Your link changed. You're linked to Steve now. Run /unlink to remove it.";
const GONE: &str = "You aren't linked anymore. Run /link to link your account.";

// Discord keeps the buttons over a restart, so their IDs stay as they are here.
fn control(action: &str) -> String {
    format!("link-notice:{action}:9:{POLARBLUNK}")
}

pub(super) fn notice_button(action: &str, label: &'static str, kind: ButtonKind) -> Button {
    Button {
        id: control(action),
        label,
        kind,
        emoji: None,
        disabled: false,
    }
}

pub(super) fn press_in_dm(core: &mut Core, action: &str, now: Instant) -> Vec<Action> {
    let mut event = press(&control(action), 9);
    if let Event::Press(press) = &mut event {
        press.server = None;
    }
    core.handle(event, now)
}

fn press_notice(core: &mut Core, action: &str, user: u64, now: Instant) -> Vec<Action> {
    let mut event = press(&control(action), user);
    if let Event::Press(press) = &mut event {
        press.message = Some(NOTICE_REPLY);
    }
    core.handle(event, now)
}

// The member is linked to PolarBlunk and got the notice.
fn noticed() -> (Core, Instant) {
    let (mut core, now) = core_with_link_notice();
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

// Discord refused the DM, so the notice went to the channel.
fn replied() -> (Core, Instant) {
    let (mut core, now) = noticed();
    let refused = Event::DirectMessageFailed {
        link: link(9, "PolarBlunk"),
        refused: true,
        reply: PostOutcome::Message(NOTICE_REPLY),
    };
    assert_eq!(core.handle(refused, now), []);
    (core, now)
}

fn deletes_reply(actions: &[Action]) -> bool {
    actions.contains(&delete_reply())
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

// A card of one sentence without a heading.
fn closed(text: &str, color: u32) -> Action {
    Action::Respond {
        interaction: interaction("b1"),
        response: Response::UpdateCard(Card::new(color, None, vec![text.into()], Vec::new())),
    }
}

fn private_notice() -> Action {
    reply("b1", notice_card(), true)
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
    core.handle(access(false), now);
    assert_eq!(press_notice(&mut core, "show", 9, now), [private_notice()]);
}

#[test]
fn keep_link_keeps_the_link_and_closes_the_notice() {
    let (mut core, now) = noticed();
    assert_eq!(
        press_notice(&mut core, "keep", 9, now),
        [closed("You kept the link to PolarBlunk.", GREEN)]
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
            player_names: super::player_links::directory_knows(&["PolarBlunk"]),
            ..Kept::default()
        },
    ));
    for (mut core, now) in [noticed(), restarted] {
        let actions = press_notice(&mut core, "unlink", 9, now);
        assert_eq!(
            actions.first(),
            Some(&closed(
                "PolarBlunk is no longer linked to your Discord account.",
                RED
            ))
        );
        assert!(
            actions.contains(&Action::Save(Part::Links(Vec::new()))),
            "{actions:?}"
        );
    }
}

#[test]
fn the_reply_in_the_channel_goes_after_five_minutes() {
    let (mut core, now) = replied();
    let before = core.handle(Event::Tick, now + Duration::from_secs(299));
    assert!(!deletes_reply(&before), "{before:?}");
    let due = core.handle(Event::Tick, now + Duration::from_secs(300));
    assert!(deletes_reply(&due), "{due:?}");
    let after = core.handle(Event::Tick, now + Duration::from_secs(301));
    assert!(!deletes_reply(&after), "{after:?}");
}

#[test]
fn a_reply_that_is_gone_is_not_deleted_again() {
    let shown = |core: &mut Core, now| press_notice(core, "show", 9, now);
    let deleted =
        |core: &mut Core, now| core.handle(Event::MessagesDeleted(vec![NOTICE_REPLY.message]), now);
    let ways: [fn(&mut Core, Instant) -> Vec<Action>; 2] = [shown, deleted];
    for gone in ways {
        let (mut core, now) = replied();
        gone(&mut core, now);
        let due = core.handle(Event::Tick, now + Duration::from_secs(300));
        assert!(!deletes_reply(&due), "{due:?}");
    }
}

fn access(can_post: bool) -> Event {
    let channels = BotAccess {
        channels: [(GUILD_CHANNEL, can_post)].into(),
        ..BotAccess::default()
    };
    access_on(SERVER, channels)
}

#[test]
fn a_reply_that_the_bot_cannot_reach_goes_when_the_access_is_back() {
    let (mut core, now) = replied();
    core.handle(access(false), now);
    let due = now + Duration::from_secs(300);
    let without = core.handle(Event::Tick, due);
    assert!(!deletes_reply(&without), "{without:?}");
    let back = core.handle(access(true), due + Duration::from_secs(60));
    assert!(deletes_reply(&back), "{back:?}");
}

// The bridge does not know its reply after a restart, so nothing would delete it then. Discord can
// take the rest of the stop's time, so the save goes before each post and the delete after them.
#[test]
fn a_stop_keeps_the_notice_first_and_deletes_the_reply_last() {
    let (mut core, now) = replied();
    let stop = core.handle(Event::ShuttingDown(StopReason::Sigterm), now);
    let at = |wanted: &dyn Fn(&Action) -> bool| stop.iter().position(wanted).unwrap();
    let kept = Action::Save(Part::LinkNotices(vec![link(9, "PolarBlunk")]));
    let save = at(&|action| *action == kept);
    let alert = at(&|action| matches!(action, Action::Alert { .. }));
    assert!(save < alert, "{stop:?}");
    assert_eq!(stop.last(), Some(&delete_reply()), "{stop:?}");
}

// A delete at the stop can fail, so the old reply and the kept notice both stand after it.
#[test]
fn a_button_of_the_old_reply_ends_the_notice_that_waits() {
    for action in ["show", "keep", "unlink"] {
        let (mut core, now) = connected_core_with((
            settings(),
            Kept {
                links: vec![link(9, "PolarBlunk")],
                link_notices: vec![link(9, "PolarBlunk")],
                player_names: super::player_links::directory_knows(&["PolarBlunk"]),
                ..Kept::default()
            },
        ));
        let pressed = press_notice(&mut core, action, 9, now);
        assert!(
            pressed.contains(&Action::Save(Part::LinkNotices(Vec::new()))),
            "{action}: {pressed:?}"
        );
        let spoken = core.handle(discord("Alice", "hi"), now);
        assert!(
            !(spoken.iter()).any(|action| matches!(action, Action::LinkNotice { .. })),
            "{action}: {spoken:?}"
        );
    }
}
