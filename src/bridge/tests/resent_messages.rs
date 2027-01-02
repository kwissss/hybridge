// Discord sends the messages that the bridge missed once the gateway connection is back. The time
// in the ID of a message says when its author wrote it.
use super::bans::ban;
use super::invites::prefix_invite;
use super::lost_replies::{TOO_OLD, lost_reply};
use super::mute_sync::mute;
use super::player_links::{id, link};
use super::raw_lines::raw_settings;
use super::*;

// The example of an ID in Discord's documentation, with its time in Unix milliseconds.
const EXAMPLE_ID: u64 = 175_928_847_299_117_063;
const EXAMPLE_TIME: u64 = 1_462_015_105_796;

// A settled core gets its next event 3 seconds after the wall clock of the settings.
const ARRIVAL: u64 = 1_700_000_003_000;

// The ID of a message that was written at a time in Unix milliseconds.
fn id_at(ms: u64) -> NonZeroU64 {
    id(EXAMPLE_ID + ((ms - EXAMPLE_TIME) << 22))
}

// The ID of a message that was written this long before it came.
fn id_ago(ms: u64) -> NonZeroU64 {
    id_at(ARRIVAL - ms)
}

fn resent_as(id: NonZeroU64, message: DiscordMessage) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        id,
        resent: true,
        ..message
    }))
}

fn resent(id: NonZeroU64, content: &str) -> Event {
    resent_as(id, message(content))
}

fn too_old(id: NonZeroU64) -> [Action; 3] {
    [
        rejected(id),
        lost(id, LostReason::TooOld),
        lost_reply(id.get(), TOO_OLD),
    ]
}

fn unmarked(id: NonZeroU64) -> Event {
    discord_with_id(id.get(), "hi")
}

#[test]
fn a_resent_message_of_15_seconds_is_lost_and_a_younger_one_goes() {
    let (old, older) = (id_ago(15_000), id_ago(300_000));
    for (label, event, expected) in [
        ("14 s", resent(id_ago(14_000), "hi"), vec![gc("Alice: hi")]),
        (
            "14.999 s",
            resent(id_ago(14_999), "hi"),
            vec![gc("Alice: hi")],
        ),
        ("15 s", resent(old, "hi"), too_old(old).into()),
        ("5 minutes", resent(older, "hi"), too_old(older).into()),
        (
            "an ID in the future",
            resent(id_at(ARRIVAL + 60_000), "hi"),
            vec![gc("Alice: hi")],
        ),
        ("no mark", unmarked(older), vec![gc("Alice: hi")]),
    ] {
        let (mut core, now) = settled_core();
        let actions = core.handle(event, now);
        assert_eq!(actions, expected, "{label}");
        let sent = sends_over_time(&mut core, actions, now);
        let goes = expected == [gc("Alice: hi")];
        assert_eq!(!sent.is_empty(), goes, "{label}: {sent:?}");
    }
}

// The limit counts from when the member wrote it.
#[test]
fn a_resent_message_that_waits_for_hypixel_is_lost_15_seconds_after_it_was_written() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let id = id_ago(10_000);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(core.handle(resent(id, "hi"), now), []);
    assert_eq!(core.handle(Event::Tick, at(4999)), []);
    assert_eq!(core.handle(Event::Tick, at(5000)), too_old(id));
}

// Hypixel calls the message a repeat, so it goes again, and its age counts for that line too.
#[test]
fn a_second_try_of_a_resent_message_keeps_its_age() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let id = id_ago(14_800);
    assert_eq!(core.handle(resent(id, "hi"), now), [gc("Alice: hi")]);
    assert_eq!(core.handle(line(REPEAT), at(100)), []);
    assert_eq!(core.handle(Event::Tick, at(500)), too_old(id));
}

#[test]
fn the_command_of_an_old_resent_message_does_not_run() {
    let sent = |age| {
        let (mut core, now) = settled_core();
        let actions = core.handle(resent(id_ago(age), "!online"), now);
        sends_over_time(&mut core, actions, now)
    };
    let query = Action::SendInGame(ONLINE_QUERY.into());
    assert_eq!(sent(10_000)[..2], [gc("Alice: !online"), query]);
    assert_eq!(sent(15_000), []);
    let (mut core, now) = settled_core();
    let id = id_ago(15_000);
    assert_eq!(core.handle(resent(id, "!online"), now), too_old(id));
}

#[test]
fn an_old_officer_command_with_the_prefix_does_not_run() {
    let typed = |age| {
        let Event::DiscordMessage(invite) = prefix_invite("Steve", &[OFFICER_ROLE]) else {
            unreachable!()
        };
        resent_as(id_ago(age), *invite)
    };
    let sent = |age| {
        let (mut core, now) = settled_core_with(knows_steve());
        let actions = core.handle(typed(age), now);
        sends_over_time(&mut core, actions, now)
    };
    let invite = Action::SendInGame(format!("g invite {STEVE}"));
    assert_eq!(sent(10_000), [invite]);
    assert_eq!(sent(15_000), []);
    let (mut core, now) = settled_core_with(knows_steve());
    assert_eq!(core.handle(typed(15_000), now), too_old(id_ago(15_000)));
}

// The author of `message` is member 9.
fn linked() -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        ..knows_steve()
    }
}

// The message would not reach the game either way, so the answer is the one for a new message.
#[test]
fn an_old_message_of_a_member_who_is_kept_out_gets_the_usual_answer() {
    type New = fn() -> (Core, Instant);
    let rows: [(&str, New); 3] = [
        ("banned", || {
            settled_core_with(Kept {
                bans: vec![ban("griefing", None)],
                ..linked()
            })
        }),
        ("muted", || {
            settled_core_with(Kept {
                mutes: vec![mute(STEVE, 3600, &[9])],
                ..linked()
            })
        }),
        ("no link", || {
            settled_core_with(settings().with_only_linked(true))
        }),
    ];
    for (label, new) in rows {
        let answer = |event| {
            let (mut core, now) = new();
            let actions = core.handle(event, now);
            assert_eq!(sends_over_time(&mut core, Vec::new(), now), [], "{label}");
            actions
        };
        let id = id_ago(15_000);
        let usual = answer(unmarked(id));
        assert_eq!(usual[0], rejected(id), "{label}");
        assert!(matches!(usual[1..], [Action::Reply { .. }]), "{label}");
        for content in ["hi", "!online", "!pick a, b", "!link"] {
            assert_eq!(answer(resent(id, content)), usual, "{label}: {content}");
        }
    }
}

#[test]
fn two_old_messages_of_one_member_get_two_reactions_and_one_reply() {
    let (mut core, now) = settled_core();
    let (first, second) = (id_ago(60_000), id_ago(59_000));
    assert_eq!(core.handle(resent(first, "one"), now), too_old(first));
    assert_eq!(
        core.handle(resent(second, "two"), now),
        [rejected(second), lost(second, LostReason::TooOld)]
    );
}

#[test]
fn an_old_message_gets_no_reaction_for_a_cut_or_a_censored_text() {
    let long = "a".repeat(5000);
    for content in ["bad", &long] {
        let new = || settled_core_with(settings().with_filtered_words(vec!["bad".into()]));
        let (mut core, now) = new();
        let young = core.handle(resent(id_ago(0), content), now);
        let reacts = |action: &Action| matches!(action, Action::AddReaction { .. });
        assert!(young.iter().any(reacts), "{young:?}");
        let (mut core, now) = new();
        let id = id_ago(15_000);
        assert_eq!(core.handle(resent(id, content), now), too_old(id));
    }
}

#[test]
fn the_link_notice_waits_for_the_message_after_an_old_one() {
    let kept = |mutes| Kept {
        link_notices: vec![link(9, "Steve")],
        mutes,
        ..linked()
    };
    let has_notice = |actions: &[Action]| {
        (actions.iter()).any(|action| matches!(action, Action::LinkNotice { .. }))
    };
    for mutes in [vec![], vec![mute(STEVE, 3600, &[9])]] {
        let (mut core, now) = settled_core_with(kept(mutes));
        let old = core.handle(resent(id_ago(60_000), "hi"), now);
        assert!(!has_notice(&old), "{old:?}");
        let new = core.handle(unmarked(MESSAGE_ID), now);
        assert!(has_notice(&new), "{new:?}");
    }
}

// The arrival queued the line, so the trace of the send names that event.
#[test]
fn a_resent_message_that_waits_names_the_event_that_queued_it() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let (actions, note) = core.handle_traced(resent(id_ago(5000), "one"), now);
    assert_eq!(actions, [gc("Alice: one")]);
    assert_eq!(note.sent.unwrap().queued, None);
    core.handle(resent(id_ago(4000), "two"), at(10));
    core.handle(echo("Alice: one"), at(300));
    let (actions, note) = core.handle_traced(Event::Tick, at(500));
    assert_eq!(actions, [gc("Alice: two")]);
    assert_eq!(note.sent.unwrap().queued, Some(at(10)));
}

#[test]
fn an_old_raw_line_of_the_test_webhook_goes() {
    let webhook = message("").user;
    let settings = raw_settings().with_test_webhook(webhook);
    let (mut core, now) = settled_core_with(settings);
    assert_eq!(
        sends(core.handle(resent(id_ago(60_000), "/raw g online"), now)),
        [Action::SendInGame("g online".into())]
    );
}
