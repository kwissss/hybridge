use super::panel::{member_press, panel_press};
use super::player_links::{id, press};
use super::waitlist::{
    ONE, SIGN_UP_CHANNEL, SIGN_UP_MESSAGE, open_waitlist, saved, sign_up, sign_up_access,
};
use super::*;

fn at(message: u64) -> MessageRef {
    MessageRef {
        channel: id(SIGN_UP_CHANNEL),
        message: id(message),
    }
}

#[test]
fn a_join_before_discord_named_the_sign_up_message_shows_once_the_id_comes() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(SIGN_UP_MESSAGE)]), now);
    let next = posted(&deleted, Some(at(61)));
    let joined = core.handle(press("waitlist:join", 8), now);
    // Control: the member is in the queue before Discord names the message.
    assert!(joined.contains(&saved(&[8], None)), "{joined:?}");
    let named = core.handle(next, now);
    assert!(named.contains(&saved(&[8], Some(at(61)))), "{named:?}");
    let edit = Action::EditMessage {
        message: at(61),
        card: sign_up(ONE, "1 player is waiting."),
        enabled: true,
        pings: Vec::new(),
    };
    assert!(named.contains(&edit), "no edit in {named:#?}");
}

#[test]
fn two_joins_before_the_id_show_both_players() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(SIGN_UP_MESSAGE)]), now);
    core.handle(press("waitlist:join", 8), now);
    core.handle(press("waitlist:join", 9), now);
    let named = core.handle(posted(&deleted, Some(at(61))), now);
    let edit = Action::EditMessage {
        message: at(61),
        card: sign_up(super::waitlist::TWO, "2 players are waiting."),
        enabled: true,
        pings: Vec::new(),
    };
    assert_eq!(named, [saved(&[8, 9], Some(at(61))), edit]);
}

// The channel leaves and comes back before Discord names the first post.
fn only_one_stays_open(first: &[Action], last: &[Action], core: &mut Core, now: Instant) {
    let mut named = core.handle(posted(first, Some(at(61))), now);
    named.extend(core.handle(posted(last, Some(at(63))), now));
    // Control: the bridge keeps the second message.
    assert!(named.contains(&saved(&[], Some(at(63)))), "{named:#?}");
    let closes = |action: &Action| matches!(action, Action::EditMessage { message, enabled: false, .. } if *message == at(61));
    assert!(named.iter().any(closes), "the first message stays open");
}

#[test]
fn a_sign_up_channel_that_comes_back_before_the_id_keeps_one_message() {
    let other = "51";
    for between in [vec![other], vec![]] {
        let (mut core, now) = ready_core();
        let access = BotAccess {
            channels: [(id(SIGN_UP_CHANNEL), true), (id(51), true)].into(),
            ..BotAccess::default()
        };
        core.handle(bot_access(access), now);
        let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
        core.handle(open, now);
        let mut set = |channel: &[&str], button| {
            let picked = panel_press("set:joining.waitlist_channel", channel, button);
            core.handle(picked, now)
        };
        let first = set(&["50"], "b1");
        set(&between, "b2");
        let last = set(&["50"], "b3");
        only_one_stays_open(&first, &last, &mut core, now);
    }
}

#[test]
fn access_that_comes_back_before_the_id_keeps_one_sign_up_message() {
    let settings = settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL)));
    let mut core = core_from(settings);
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let first = core.handle(sign_up_access(true), now);
    core.handle(sign_up_access(false), now);
    let last = core.handle(sign_up_access(true), now);
    let posts = |actions: &[Action]| {
        (actions.iter())
            .filter(|action| matches!(action, Action::Post { .. }))
            .count()
    };
    assert_eq!(
        posts(&first),
        1,
        "control: the first access posts the message"
    );
    if posts(&last) == 0 {
        return;
    }
    only_one_stays_open(&first, &last, &mut core, now);
}

#[test]
fn the_same_number_at_the_id_needs_no_edit() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(SIGN_UP_MESSAGE)]), now);
    core.handle(press("waitlist:join", 8), now);
    core.handle(press("waitlist:leave", 8), now);
    let named = core.handle(posted(&deleted, Some(at(61))), now);
    assert_eq!(named, [saved(&[], Some(at(61)))]);
}

// A variable's channel stays after the move, so it does not tell that the post is an old one.
#[test]
fn a_move_before_the_id_closes_the_sign_up_message() {
    let settings = settings()
        .with_waitlist_channel(Some(id(SIGN_UP_CHANNEL)))
        .with_sources(vec![(
            Key::WaitlistChannel,
            Source::Env {
                var: "HYBRIDGE__JOINING__WAITLIST_CHANNEL".into(),
            },
        )]);
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    };
    let mut core = core_from((settings, kept));
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let first = core.handle(sign_up_access(true), now);
    let open = member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    core.handle(panel_press("move:server", &[], "b2"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b3"), now);
    // Control: the bridge left its server.
    assert!(
        moved.contains(&Action::Save(Part::BridgeServer(None))),
        "{moved:?}"
    );
    let named = core.handle(posted(&first, Some(at(61))), now);
    assert!(
        matches!(
            named.as_slice(),
            [Action::EditMessage { message, enabled: false, .. }] if *message == at(61)
        ),
        "{named:?}"
    );
}

#[test]
fn a_waitlist_that_closes_before_the_id_closes_the_sign_up_message() {
    let (mut core, now) = ready_core();
    core.handle(sign_up_access(true), now);
    let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let mut set = |channel: &[&str], button| {
        let picked = panel_press("set:joining.waitlist_channel", channel, button);
        core.handle(picked, now)
    };
    let first = set(&["50"], "b1");
    set(&[], "b2");
    let named = core.handle(posted(&first, Some(at(61))), now);
    assert!(
        matches!(
            named.as_slice(),
            [Action::EditMessage { message, enabled: false, .. }] if *message == at(61)
        ),
        "{named:?}"
    );
}
