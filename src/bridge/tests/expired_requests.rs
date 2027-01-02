use super::bans::ban;
use super::escaped_officer_names::admin_slash;
use super::invites::INVITED;
use super::join_requests::{
    CARD, JOINED, NOT_BANNED, NOT_LINKED, REQUEST, edits, request_posted, without_key,
};
use super::moderation::{audit_at, button_interaction, officer_slash, press, refusal_card, result};
use super::*;

pub(super) const EXPIRY: Duration = Duration::from_secs(300);
const DAY: Duration = Duration::from_secs(24 * 3600);

// The card of a second request.
const SECOND: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(71).unwrap(),
};

fn invite_button() -> Button {
    Button {
        id: "join-invite:Steve".into(),
        label: "Invite",
        danger: false,
        emoji: None,
        disabled: false,
    }
}

pub(super) fn expired_card(facts: &str, buttons: Vec<Button>) -> Card {
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(RED),
        head: Some(CardHead::Thumbnail(STEVE)),
        waits: None,
        sections: vec![
            "## ⌛ Join request\nThe request from **Steve** expired.".into(),
            facts.into(),
        ],
        buttons,
    }
}

// The edit that puts the Invite button on Steve's card once his request expired.
pub(super) fn offers_invite(message: MessageRef) -> Action {
    Action::EditMessage {
        message,
        card: expired_card(
            &format!("{NOT_LINKED}\n{NOT_BANNED}"),
            vec![invite_button()],
        ),
        enabled: true,
        pings: Vec::new(),
    }
}

// The edit that leaves the expired card without a button.
pub(super) fn without_button(message: MessageRef) -> Action {
    Action::EditMessage {
        message,
        card: expired_card(&format!("{NOT_LINKED}\n{NOT_BANNED}"), vec![]),
        enabled: false,
        pings: Vec::new(),
    }
}

// The press on the card in the officer channel.
fn invite_press() -> Event {
    let mut pressed = press("join-invite:Steve", "b1");
    if let Event::Press(press) = &mut pressed {
        press.message = Some(CARD);
    }
    pressed
}

// Steve's request expired, and its card has the Invite button.
fn expired_core() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(without_key());
    request_posted(&mut core, now);
    let expired = now + EXPIRY;
    assert_eq!(
        edits(core.handle(Event::Tick, expired)),
        [offers_invite(CARD)]
    );
    (core, expired)
}

#[test]
fn an_expired_request_offers_an_invite_button() {
    let (mut core, now) = expired_core();
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(1))),
        [],
        "the card changes once"
    );
}

#[test]
fn the_button_invites_the_player_as_the_slash_command_does() {
    let (mut core, now) = expired_core();
    let actions = core.handle(invite_press(), now);
    assert!(
        actions.contains(&Action::Respond {
            interaction: button_interaction("b1"),
            response: Response::Deferred { ephemeral: true },
        }),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    let reply = "Invited Steve, who has 5m to accept.";
    let facts = [("Player", "Steve"), ("By", "<@7>")];
    assert_eq!(
        core.handle(line(INVITED), now + Duration::from_secs(5))[..2],
        [
            result(
                button_interaction("b1"),
                "Hybridge invited **[VIP] Steve**. They have 5 minutes to accept.",
                GREEN
            ),
            entry_at("Player invited", reply, GREEN, Some(STEVE), &facts, 307),
        ]
    );
}

#[test]
fn a_member_without_the_permission_cannot_invite_with_the_button() {
    let (mut core, now) = expired_core();
    let mut attempt = invite_press();
    if let Event::Press(press) = &mut attempt {
        press.roles.clear();
    }
    let text = "Only officers can use /invite.";
    assert_eq!(
        core.handle(attempt, now),
        [
            Action::Respond {
                interaction: button_interaction("b1"),
                response: Response::PrivateCard(refusal_card(text)),
            },
            audit_at("Invite", "/invite Steve", text, RED, 302),
        ]
    );
}

#[test]
fn a_press_after_a_restart_still_invites_and_changes_no_card() {
    let (mut core, now) = ready_core_with(without_key());
    let actions = core.handle(invite_press(), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    let answered = core.handle(line(INVITED), now + Duration::from_secs(5));
    assert_eq!(
        answered[0],
        result(
            button_interaction("b1"),
            "Hybridge invited **[VIP] Steve**. They have 5 minutes to accept.",
            GREEN
        )
    );
    assert_eq!(edits(answered), []);
}

#[test]
fn the_button_goes_away_a_day_after_the_request_expired() {
    let (mut core, now) = expired_core();
    let last = now + DAY - Duration::from_secs(1);
    assert_eq!(edits(core.handle(Event::Tick, last)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + DAY)),
        [without_button(CARD)]
    );
    assert_eq!(edits(core.handle(line(JOINED), now + DAY)), []);
}

#[test]
fn only_an_invite_from_the_button_that_hypixel_took_ends_it() {
    let slash = || officer_slash("invite", &["Steve"], "t1");
    let cases = [
        ("sent", invite_press(), INVITED, vec![without_button(CARD)]),
        ("refused", invite_press(), "Your guild is full!", vec![]),
        ("sent with /invite", slash(), INVITED, vec![]),
    ];
    for (label, asked, reply, expected) in cases {
        let (mut core, now) = expired_core();
        let actions = core.handle(asked, now);
        assert_eq!(edits(actions), [], "{label}: before the answer");
        let answered = now + Duration::from_secs(1);
        core.handle(Event::Tick, answered);
        assert_eq!(
            edits(core.handle(line(reply), answered)),
            expected,
            "{label}"
        );
    }
}

#[test]
fn a_join_ends_the_button() {
    let (mut core, now) = expired_core();
    let joined = Action::EditMessage {
        message: CARD,
        card: Card {
            color: Some(GREEN),
            sections: vec![
                "## ✅ Join request\n**Steve** joined the guild.".into(),
                format!("{NOT_LINKED}\n{NOT_BANNED}"),
            ],
            ..expired_card("", vec![])
        },
        enabled: false,
        pings: Vec::new(),
    };
    assert_eq!(edits(core.handle(line(JOINED), now)), [joined]);
    assert_eq!(edits(core.handle(Event::Tick, now + DAY)), []);
}

#[test]
fn a_ban_ends_the_button() {
    let (mut core, now) = expired_core();
    assert_eq!(
        edits(core.handle(admin_slash("ban", &["Steve", "griefing"], "t2"), now)),
        [without_button(CARD)]
    );
}

#[test]
fn a_new_request_gets_its_own_card_and_ends_the_old_button() {
    let (mut core, now) = expired_core();
    let again = core.handle(line(REQUEST), now);
    core.handle(posted(&again, Some(SECOND)), now);
    assert_eq!(edits(again), [without_button(CARD)]);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [offers_invite(SECOND)]
    );
}

#[test]
fn the_card_of_a_banned_player_gets_no_button() {
    let banned_at_the_request = || {
        let (settings, kept) = without_key();
        let ends = Some(wall(60));
        let bans = vec![ban("griefing", ends)];
        let (mut core, now) = ready_core_with((settings, Kept { bans, ..kept }));
        request_posted(&mut core, now);
        (core, now)
    };
    let banned_since = || {
        let (mut core, now) = ready_core_with(without_key());
        request_posted(&mut core, now);
        core.handle(admin_slash("ban", &["Steve", "griefing"], "t2"), now);
        (core, now)
    };
    let cases = [
        // The ban ended before the request expired.
        (
            "at the request",
            banned_at_the_request(),
            "🚫 Banned: griefing",
        ),
        ("since the request", banned_since(), "🚫 Banned: griefing"),
    ];
    for (label, (mut core, now), ban) in cases {
        assert_eq!(
            edits(core.handle(Event::Tick, now + EXPIRY)),
            [Action::EditMessage {
                message: CARD,
                card: expired_card(&format!("{NOT_LINKED}\n{ban}"), vec![]),
                enabled: false,
                pings: Vec::new(),
            }],
            "{label}"
        );
    }
}

#[test]
fn a_card_that_discord_names_after_the_request_expired_gets_the_button() {
    let (mut core, now) = ready_core_with(without_key());
    let post = core.handle(line(REQUEST), now);
    let expired = now + EXPIRY;
    assert_eq!(edits(core.handle(Event::Tick, expired)), []);
    assert_eq!(
        core.handle(posted(&post, Some(CARD)), expired),
        [offers_invite(CARD)]
    );
}
