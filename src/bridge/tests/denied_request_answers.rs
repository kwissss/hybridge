use super::approvals::{SECOND_OFFICER, press_by};
use super::denied_requests::{denied_card, deny, edited, on_card, unchanged};
use super::expired_requests::EXPIRY;
use super::join_requests::{CARD, JOINED, NOT_LINKED, REQUEST, edits, skycrypt, without_key};
use super::link_members::guild_list;
use super::members_page::{feed, officer_opens};
use super::moderation::{button_interaction, updated};
use super::unnamed_request_cards::{mojang, unnamed_card};
use super::*;

const SECOND: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(71).unwrap(),
};

fn private(title: &str, text: &str) -> Vec<Action> {
    vec![Action::Respond {
        interaction: button_interaction("b1"),
        response: Response::PrivateCard(answer(title, text, RED)),
    }]
}

const DENIED: &str = "<@7> already denied this request.";
const ENDED: &str = "This request already ended.";

fn by_second_officer(control: &str) -> Event {
    let mut pressed = press_by(control, SECOND_OFFICER, OFFICER_ROLE, "b1");
    if let Event::Press(press) = &mut pressed {
        press.message = Some(CARD);
    }
    pressed
}

// A request of Steve at each of these seconds, whose card Discord names.
fn requests(at: &[(u64, MessageRef)]) -> (Core, Instant) {
    let (mut core, now) = settled_core_with(without_key());
    for (seconds, message) in at {
        let at = now + Duration::from_secs(*seconds);
        let post = core.handle(line(REQUEST), at);
        core.handle(posted(&post, Some(*message)), at);
    }
    (core, now)
}

fn is_denied(edit: &Action, on: MessageRef) -> bool {
    matches!(edit, Action::EditMessage { message, card, .. }
        if *message == on && card.sections[0].contains("request was denied"))
}

// Another officer's screen can still show the buttons.
#[test]
fn accept_and_a_second_deny_on_a_denied_card_say_who_denied_it() {
    for (control, title) in [("join-accept:Steve", "Accept"), ("join-deny:Steve", "Deny")] {
        let (mut core, now) = requests(&[(0, CARD)]);
        core.handle(deny(CARD), now);
        let actions = core.handle(by_second_officer(control), now);
        assert_eq!(actions, private(title, DENIED), "{control}");
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{control}");
    }
}

#[test]
fn a_member_without_the_right_learns_nothing_from_accept_on_a_denied_card() {
    let refusal = |denied: bool| {
        let (mut core, now) = requests(&[(0, CARD)]);
        if denied {
            core.handle(deny(CARD), now);
        }
        let mut attempt = on_card("join-accept:Steve", CARD, "b1");
        if let Event::Press(press) = &mut attempt {
            press.roles.clear();
        }
        core.handle(attempt, now)
    };
    assert_eq!(refusal(true), refusal(false));
}

#[test]
fn a_new_request_after_a_denial_has_a_card_of_its_own() {
    for accepts in [true, false] {
        let (mut core, now) = requests(&[(0, CARD)]);
        core.handle(deny(CARD), now);
        let later = now + Duration::from_secs(60);
        let again = core.handle(line(REQUEST), later);
        assert!(edited(&again).is_empty(), "the denied card stays");
        // Discord has not named the new card yet, so the message of the press tells them apart.
        assert_eq!(core.handle(deny(CARD), later), private("Deny", DENIED));
        core.handle(posted(&again, Some(SECOND)), later);
        if accepts {
            let accepted = core.handle(on_card("join-accept:Steve", SECOND, "b2"), later);
            assert!(
                accepted.contains(&Action::SendInGame(format!("g accept {STEVE}"))),
                "{accepted:?}"
            );
        } else {
            let denied = edits(core.handle(deny(SECOND), later));
            assert!(
                matches!(&denied[..], [edit] if is_denied(edit, SECOND)),
                "{denied:?}"
            );
        }
        assert_eq!(edits(core.handle(Event::Tick, now + EXPIRY)), []);
    }
}

#[test]
fn a_denial_reaches_the_other_open_cards_of_the_player_with_one_log_entry() {
    let (mut core, now) = requests(&[(0, CARD), (60, SECOND)]);
    let actions = core.handle(deny(SECOND), now + Duration::from_secs(60));
    let [respond, first, second, entry] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!(*respond, unchanged("b1"));
    assert!(
        is_denied(first, CARD) && is_denied(second, SECOND),
        "{actions:?}"
    );
    let card = |edit: &Action| match edit {
        Action::EditMessage { card, .. } => card.clone(),
        _ => panic!("{edit:?}"),
    };
    assert_eq!(
        card(first),
        card(second),
        "they show the same officer and time"
    );
    assert!(matches!(entry, Action::Audit { .. }), "{entry:?}");
}

// Mojang is down, so neither card has a UUID.
#[test]
fn a_denial_without_a_uuid_leaves_the_cards_of_other_players_open() {
    let (mut core, now) = unnamed_card();
    core.handle(line(&REQUEST.replace("Steve", "Alex")), now);
    let no_answer = fetched_with_limit(Fetch::UuidOfName("alex".into()), 500, "", None);
    let post = core.handle(no_answer, now);
    core.handle(posted(&post, Some(SECOND)), now);
    let denied = edits(core.handle(deny(CARD), now));
    assert!(
        matches!(&denied[..], [edit] if is_denied(edit, CARD)),
        "{denied:?}"
    );
    let alex = core.handle(on_card("join-deny:Alex", SECOND, "b2"), now);
    assert!(
        alex.iter().any(|action| is_denied(action, SECOND)),
        "{alex:?}"
    );
}

// What ends the request of Steve's card.
type End = fn(&mut Core, Instant);

#[test]
fn deny_on_a_card_that_ended_or_expired_changes_nothing() {
    let after = |seconds: u64| Duration::from_secs(seconds);
    let named_late = || {
        let (mut core, now) = settled_core_with(without_key());
        let post = core.handle(line(REQUEST), now);
        core.handle(line(JOINED), now);
        (core, now, post)
    };
    let cases: [(&str, End, Duration); 5] = [
        (
            "joined",
            |core, now| {
                core.handle(line(JOINED), now);
            },
            after(1),
        ),
        (
            "expired",
            |core, now| {
                core.handle(Event::Tick, now + EXPIRY);
            },
            after(301),
        ),
        ("expired without a tick", |_, _| {}, EXPIRY),
        (
            "without the Invite button",
            |core, now| {
                core.handle(Event::Tick, now + EXPIRY);
                core.handle(Event::Tick, now + EXPIRY + Duration::from_secs(24 * 3600));
            },
            EXPIRY + after(24 * 3600),
        ),
        (
            "denied, and the 5 minutes are over",
            |core, now| {
                core.handle(deny(CARD), now);
                core.handle(Event::Tick, now + EXPIRY);
            },
            EXPIRY,
        ),
    ];
    for (label, end, pressed) in cases {
        let (mut core, now) = requests(&[(0, CARD)]);
        end(&mut core, now);
        let mut actions = without_saves(core.handle(deny(CARD), now + pressed));
        // The end of the 5 minutes comes right after the press.
        actions.retain(|action| !matches!(action, Action::EditMessage { .. }));
        assert_eq!(actions, private("Deny", ENDED), "{label}");
    }
    // The card ended before Discord named it.
    let (mut core, now, _) = named_late();
    assert_eq!(core.handle(deny(CARD), now), private("Deny", ENDED));
    let (mut core, now, post) = named_late();
    core.handle(posted(&post, Some(CARD)), now);
    assert_eq!(core.handle(deny(CARD), now), private("Deny", ENDED));
}

// After a restart, the bridge knows only what the button says.
#[test]
fn deny_on_a_card_from_before_a_restart_replaces_its_message() {
    let (mut core, now) = settled_core_with(without_key());
    let heading = "### Steve's request was denied\n-# Denied by <@7> <t:1700000003:R>";
    let card = Card {
        sections: vec![heading.into()],
        ..denied_card(&[])
    };
    let facts = [("Player", "Steve"), ("By", "<@7>")];
    assert_eq!(
        core.handle(deny(CARD), now),
        [
            updated(card),
            log_entry("❌", "Join request denied", RED, Some(STEVE), &facts, 3),
        ]
    );
    for (control, title) in [("join-deny:Steve", "Deny"), ("join-accept:Steve", "Accept")] {
        assert_eq!(
            core.handle(by_second_officer(control), now),
            private(title, DENIED)
        );
    }
}

#[test]
fn deny_on_a_card_from_before_a_restart_says_that_the_player_is_in_the_guild() {
    let (mut core, now) = settled_core_with(without_key());
    let at = now + Duration::from_secs(65);
    officer_opens(&mut core, at);
    feed(&mut core, guild_list(&["Steve"]), at);
    let card = Card {
        color: Some(GREEN),
        sections: vec!["### Steve joined the guild".into()],
        ..denied_card(&[])
    };
    assert_eq!(core.handle(deny(CARD), at), [updated(card)]);
}

// Nobody knows the UUID, so the card has no head.
#[test]
fn deny_on_a_card_from_before_a_restart_works_without_the_uuid() {
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    let denied = core.handle(deny(CARD), now);
    let [
        Action::Respond {
            response: Response::UpdateCard(card),
            ..
        },
        Action::Audit { .. },
    ] = denied.as_slice()
    else {
        panic!("{denied:?}");
    };
    assert_eq!(
        (&card.head, &card.buttons[..]),
        (&None, &[skycrypt("Steve")][..])
    );
}

// Mojang is down at the request. The officer denies it, and the player asks again.
#[test]
fn a_denied_card_without_a_uuid_stays_denied_at_a_new_request() {
    let (mut core, now) = unnamed_card();
    core.handle(deny(CARD), now);
    let later = now + Duration::from_secs(60);
    core.handle(line(REQUEST), later);
    let again = core.handle(mojang(200), later);
    assert!(edited(&again).is_empty());
    let text = format!("{again:?}");
    assert!(
        text.contains("wants to join the guild") && text.contains(NOT_LINKED),
        "{text}"
    );
    core.handle(posted(&again, Some(SECOND)), later);
    assert_eq!(edits(core.handle(Event::Tick, now + EXPIRY)), []);
}
