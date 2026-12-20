use super::auto_links::press;
use super::join_requests::{JOINED, REQUEST};
use super::offers::{
    DAY, INVITED, audit, core_with_offer, core_with_offer_dm, dm_ref, ended, offer, offer_buttons,
    offer_card, saved_offers,
};
use super::waitlist::{TWO, edited, open_waitlist, private, refused, sign_up_ref, state};
use super::*;

#[test]
fn the_offer_holder_is_accepted_at_once_and_the_offer_ends() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(4);
    assert_eq!(without_ends(core.handle(line(INVITED), later)), []);
    assert_eq!(
        core.handle(line(REQUEST), later),
        [Action::SendInGame("g accept Steve".into())],
        "auto-accept is off"
    );
    assert_eq!(
        without_ends(core.handle(line(JOINED), later)),
        [
            entry_at(
                "Join request accepted",
                JOINED,
                GREEN,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("Reason", "Holds an offer from the waitlist.")
                ],
                6
            ),
            ended("they joined the guild"),
            saved_offers(&[9], vec![]),
            // The offer found Steve's UUID, 6 seconds after the wall clock started.
            Action::Save(Part::JoinDates(vec![JoinDate {
                uuid: STEVE,
                joined: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_006),
                celebrated: None,
            }])),
            steve_joined(),
        ]
    );
}

#[test]
fn later_moves_the_player_to_the_end_and_no_thanks_drops_them() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(4);
    let actions = core.handle(press("offer:later", 8), later);
    assert_eq!(
        actions[..5],
        [
            Action::Respond {
                interaction: interaction("b1"),
                response: Response::UpdateCard(offer_card(
                    "You are back on the waitlist at number 2.",
                    GREEN,
                    Vec::new()
                )),
            },
            ended("they pressed Later"),
            saved_offers(&[9, 8], vec![]),
            edited(TWO, "2 players are waiting."),
            Action::SendInGame("g info".into()),
        ]
    );
    let (mut core, now) = core_with_offer();
    let actions = core.handle(press("offer:decline", 8), now + Duration::from_secs(4));
    assert_eq!(
        actions[..4],
        [
            Action::Respond {
                interaction: interaction("b1"),
                response: Response::UpdateCard(offer_card(
                    "You left the waitlist.",
                    GREEN,
                    Vec::new()
                )),
            },
            ended("they pressed No thanks"),
            saved_offers(&[9], vec![]),
            Action::SendInGame("g info".into()),
        ]
    );
    assert_eq!(
        core.handle(press("offer:later", 8), now + Duration::from_secs(5)),
        [refused("You have no offer now.")]
    );
}

#[test]
fn the_offer_ends_after_24_hours_and_its_dm_buttons_turn_off() {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    let before = core.handle(Event::Tick, now + DAY - Duration::from_secs(1));
    assert!(
        !before
            .iter()
            .any(|action| matches!(action, Action::EditMessage { .. })),
        "{before:?}"
    );
    let actions = core.handle(Event::Tick, now + DAY);
    assert_eq!(
        actions[..3],
        [
            Action::EditMessage {
                message: dm_ref(),
                card: offer_card(
                    "The offer ended after 24 hours. Press Join on the sign-up message to wait again.",
                    RED,
                    offer_buttons()
                ),
                enabled: false,
            },
            ended("24 hours passed"),
            saved_offers(&[9], vec![]),
        ]
    );
}

#[test]
fn an_offer_survives_a_restart() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            settings,
            Kept {
                waitlist: WaitlistState {
                    offers: vec![offer(Duration::from_secs(3600), Some(dm_ref()))],
                    ..state(&[], Some(sign_up_ref()))
                },
                ..kept
            },
        )
    });
    let start = now - Duration::from_secs(3);
    assert_eq!(
        without_ends(core.handle(Event::Tick, start + Duration::from_secs(3599))),
        []
    );
    assert_eq!(
        core.handle(Event::Tick, start + Duration::from_secs(3600))[1],
        ended("24 hours passed")
    );
}

#[test]
fn the_offer_holder_can_ask_for_the_invite_again() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(4);
    assert_eq!(
        core.handle(press("offer:invite", 8), later),
        [
            private(
                "Hybridge invited Steve again. Accept it in the game within 5 minutes of logging in."
            ),
            Action::SendInGame("g invite Steve".into()),
        ]
    );
    assert_eq!(
        core.handle(press("offer:invite", 9), later),
        [refused("You have no offer now.")]
    );
}

#[test]
fn the_offer_follows_its_holder_to_a_new_name() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(4);
    // Steve's UUID under the name that Steve took after the offer.
    let mojang = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"Stevie"}"#;
    let request = line(&REQUEST.replace("Steve", "Stevie"));
    assert_eq!(
        core.handle(request, later),
        [Action::Fetch(Fetch::UuidOfName("stevie".into()))]
    );
    assert_eq!(
        without_saves(core.handle(fetched(Fetch::UuidOfName("stevie".into()), mojang), later)),
        [Action::SendInGame("g accept Stevie".into())],
        "the holder skips the queue under the new name"
    );
    let actions = core.handle(line("[VIP] Stevie joined the guild!"), later);
    let ended = audit(
        "The offer of <@8> (Stevie) ended, because they joined the guild.",
        YELLOW,
    );
    assert!(actions.contains(&ended), "{actions:?}");
}
