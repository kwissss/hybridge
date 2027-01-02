use super::join_requests::{JOINED, REQUEST};
use super::offers::{
    DAY, INVITED, audit, core_with_offer, core_with_offer_dm, dm_ref, ended, offer, offer_buttons,
    offer_card, saved_offers,
};
use super::other_guild::guild_saved;
use super::player_links::press;
use super::waitlist::{TWO, edited, open_waitlist, private, refused, sign_up_ref, state};
use super::*;

#[test]
fn the_offer_holder_is_accepted_at_once_and_the_offer_ends() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(4);
    assert_eq!(core.handle(line(INVITED), later), []);
    assert_eq!(
        core.handle(line(REQUEST), later),
        [Action::SendInGame(format!("g accept {STEVE}"))],
        "auto-accept is off"
    );
    assert_eq!(
        core.handle(line(JOINED), later),
        [
            log_entry(
                "✅",
                "Join request accepted",
                GREEN,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("By", "Auto-accept"),
                    (
                        "Reason",
                        "Steve isn't banned and holds an offer from the waitlist."
                    )
                ],
                6
            ),
            guild_saved(&[
                (super::members_page::BRIDGE_ACCOUNT, Some("Guild Master")),
                (STEVE, None),
            ]),
            ended("they joined the guild"),
            saved_offers(&[9], vec![]),
            // The offer found Steve's UUID, 6 seconds after the wall clock started.
            Action::Save(Part::JoinDates(vec![JoinDate {
                uuid: STEVE,
                joined: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_006),
                celebrated: None,
            }])),
            steve_joined(),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
        ]
    );
}

pub(super) fn offer_dm_closed_by_join() -> Action {
    Action::EditMessage {
        message: dm_ref(),
        card: offer_card(
            "You joined the guild, so this offer is closed.",
            GREEN,
            offer_buttons(),
        ),
        enabled: false,
        pings: Vec::new(),
    }
}

#[test]
fn a_join_closes_the_offer_dm_and_turns_off_its_buttons() {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    let joined = core.handle(line(JOINED), now + Duration::from_secs(5));
    let edits: Vec<_> = joined
        .iter()
        .filter(
            |action| matches!(action, Action::EditMessage { message, .. } if *message == dm_ref()),
        )
        .collect();
    assert_eq!(edits, [&offer_dm_closed_by_join()]);
    for expected in [ended("they joined the guild"), saved_offers(&[9], vec![])] {
        assert!(joined.contains(&expected), "{expected:?} in {joined:?}");
    }
}

#[test]
fn a_join_before_discord_named_the_offer_dm_closes_it_once_the_id_comes() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(5);
    let joined = core.handle(line(JOINED), later);
    assert!(
        joined.contains(&ended("they joined the guild")),
        "{joined:?}"
    );
    assert!(
        !joined
            .iter()
            .any(|action| matches!(action, Action::EditMessage { .. })),
        "{joined:?}"
    );
    assert_eq!(
        core.handle(posted(&dm, Some(dm_ref())), later),
        [offer_dm_closed_by_join()]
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
                pings: Vec::new(),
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
        without_saves(core.handle(Event::Tick, start + Duration::from_secs(3599))),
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
            Action::SendInGame(format!("g invite {STEVE}")),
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
        [Action::SendInGame(format!("g accept {STEVE}"))],
        "the holder skips the queue under the new name"
    );
    let actions = core.handle(line("[VIP] Stevie joined the guild!"), later);
    let ended = audit(
        "The offer of <@8> (Stevie) ended, because they joined the guild.",
        YELLOW,
    );
    assert!(actions.contains(&ended), "{actions:?}");
}

fn ban(player: &str) -> Event {
    super::moderation::officer_slash("ban", &[player, "griefing"], "t1")
}

fn offer_banned() -> Action {
    Action::EditMessage {
        message: dm_ref(),
        card: offer_card(
            "The offer ended, because you are banned from the guild.",
            RED,
            offer_buttons(),
        ),
        enabled: false,
        pings: Vec::new(),
    }
}

#[test]
fn a_ban_ends_the_offer_and_turns_off_its_dm_buttons() {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    let banned = core.handle(ban("Steve"), now + Duration::from_secs(5));
    for expected in [
        offer_banned(),
        ended("they got banned"),
        saved_offers(&[9], vec![]),
    ] {
        assert!(banned.contains(&expected), "{expected:?} in {banned:?}");
    }
}

#[test]
fn a_ban_before_discord_named_the_offer_dm_turns_off_its_buttons_once_the_id_comes() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(5);
    let banned = core.handle(ban("Steve"), later);
    assert!(banned.contains(&ended("they got banned")), "{banned:?}");
    assert!(
        !banned
            .iter()
            .any(|action| matches!(action, Action::EditMessage { .. })),
        "{banned:?}"
    );
    assert_eq!(
        core.handle(posted(&dm, Some(dm_ref())), later),
        [offer_banned()]
    );
}

#[test]
fn a_refused_offer_dm_changes_nothing_after_a_ban() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(5);
    let banned = core.handle(ban("Steve"), later);
    assert!(banned.contains(&ended("they got banned")), "{banned:?}");
    assert_eq!(core.handle(posted(&dm, None), later), []);
}

#[test]
fn the_late_id_of_an_earlier_offer_dm_does_not_go_to_the_next_offer() {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(line(INVITED), now + Duration::from_secs(4));
    let later = now + Duration::from_secs(5);
    core.handle(press("offer:later", 8), later);
    let read = now + Duration::from_secs(10);
    let offered = super::offers::feed(&mut core, super::offers::info("Members: 123/125"), read);
    let again = audit("Offered <@8> (Steve) a slot until <t:1700086412:f>.", GREEN);
    assert!(offered.contains(&again), "{offered:?}");
    assert_eq!(core.handle(posted(&dm, Some(dm_ref())), read), []);
}

// The link moved from one member to another after the first offer, and later went away.
#[test]
fn a_ban_ends_each_offer_of_a_player_whose_link_is_gone() {
    let (mut core, now) = ready_core_with({
        let (settings, mut kept) = open_waitlist();
        kept.links.retain(|link| link.uuid != STEVE);
        let second = Offer {
            member: super::player_links::id(9),
            ..offer(DAY, None)
        };
        kept.waitlist = WaitlistState {
            offers: vec![offer(DAY, Some(dm_ref())), second],
            ..state(&[], Some(sign_up_ref()))
        };
        (settings, kept)
    });
    // An admin's ban needs no member list for the rank limit.
    let admin = &[ADMIN_ROLE];
    let banned = core.handle(
        super::rank_limits::slash_as("ban", &["Steve", "griefing"], admin),
        now,
    );
    let second_ended = audit(
        "The offer of <@9> (Steve) ended, because they got banned.",
        YELLOW,
    );
    for expected in [
        offer_banned(),
        ended("they got banned"),
        second_ended,
        saved_offers(&[], vec![]),
    ] {
        assert!(banned.contains(&expected), "{expected:?} in {banned:?}");
    }
}

#[test]
fn the_buttons_of_a_banned_players_offer_invite_and_queue_nobody() {
    for button in ["offer:invite", "offer:later", "offer:decline"] {
        let (mut core, now) = core_with_offer();
        let later = now + Duration::from_secs(5);
        core.handle(ban("Steve"), later);
        let pressed = core.handle(press(button, 8), later);
        assert_eq!(pressed, [refused("You have no offer now.")], "{button}");
        let sent = sends_over_time(&mut core, pressed, later);
        assert!(
            !sent.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
            "{button}: {sent:?}"
        );
    }
}

#[test]
fn a_ban_of_the_offer_holder_gives_the_slot_to_the_next_player() {
    let (mut core, now) = core_with_offer();
    // Hypixel answers the invite, so the guild info is the next line that waits.
    core.handle(line(INVITED), now + Duration::from_secs(4));
    let later = now + Duration::from_secs(5);
    let banned = core.handle(ban("Steve"), later);
    let sent = sends_over_time(&mut core, banned, later);
    assert!(sent.contains(&guild_info_read()), "{sent:?}");
    let read = now + Duration::from_secs(10);
    let offered = super::offers::feed(&mut core, super::offers::info("Members: 124/125"), read);
    assert!(
        offered.contains(&audit(
            "Offered <@9> (Alex) a slot until <t:1700086412:f>.",
            GREEN
        )),
        "{offered:?}"
    );
}

#[test]
fn a_ban_of_a_player_without_an_offer_changes_no_offer() {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    let later = now + Duration::from_secs(5);
    let banned = core.handle(ban("Alex"), later);
    let kept = offer(DAY - Duration::from_secs(5), Some(dm_ref()));
    assert!(
        banned.contains(&saved_offers(&[], vec![kept])),
        "{banned:?}"
    );
    assert!(
        !banned.iter().any(|action| matches!(
            action,
            Action::EditMessage { message, .. } if *message == dm_ref()
        )),
        "{banned:?}"
    );
    assert_eq!(
        core.handle(press("offer:invite", 8), later)[0],
        private(
            "Hybridge invited Steve again. Accept it in the game within 5 minutes of logging in."
        )
    );
}

// Steve asks for the invite again while the send queue still paces the first one.
fn core_with_waiting_invite() -> (Core, Instant) {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(3);
    core.handle(line(INVITED), later);
    let pressed = core.handle(press("offer:invite", 8), later);
    assert_eq!(sends(pressed), [], "the line waits in the send queue");
    (core, later)
}

#[test]
fn a_ban_withdraws_the_invite_that_waits_in_the_send_queue() {
    let (mut core, now) = core_with_waiting_invite();
    let banned = core.handle(ban("Steve"), now);
    let sent = sends_over_time(&mut core, banned, now);
    assert!(sent.contains(&guild_info_read()), "control: {sent:?}");
    assert!(
        !sent.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
        "{sent:?}"
    );
}

// Hypixel's reply goes to the oldest invite of the player, so a withdrawn one must not take it.
#[test]
fn a_withdrawn_invite_takes_no_reply_from_a_later_one() {
    let (mut core, now) = core_with_waiting_invite();
    core.handle(ban("Steve"), now);
    sends_over_time(&mut core, vec![], now);
    let later = now + Duration::from_secs(20);
    let officer_slash = super::moderation::officer_slash;
    core.handle(officer_slash("unban", &["Steve"], "t2"), later);
    let invited = core.handle(officer_slash("invite", &["Steve"], "t3"), later);
    let sent = sends_over_time(&mut core, invited, later);
    assert!(
        sent.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
        "{sent:?}"
    );
    let answered = core.handle(line(INVITED), later + Duration::from_secs(6));
    assert!(
        answered.iter().any(|action| matches!(
            action,
            Action::EditResponse { interaction, .. } if interaction.token == "t3"
        )),
        "{answered:?}"
    );
}

// Hypixel's refusal for speed sends a line again, but not once the ban ended the offer.
#[test]
fn an_invite_refused_for_speed_after_the_ban_does_not_go_again() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(3);
    let banned = core.handle(ban("Steve"), later);
    let mut sent = sends(banned);
    sent.extend(sends(core.handle(line(TOO_FAST), later)));
    let sent_later = sends_over_time(&mut core, vec![], later);
    sent.extend(sent_later);
    assert!(
        !sent.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
        "{sent:?}"
    );
}

#[test]
fn an_offer_that_ends_with_a_button_withdraws_its_waiting_invite() {
    for button in ["offer:later", "offer:decline"] {
        let (mut core, now) = core_with_waiting_invite();
        core.handle(press(button, 8), now);
        let banned = core.handle(ban("Steve"), now + Duration::from_millis(500));
        let sent = sends_over_time(&mut core, banned, now);
        assert!(sent.contains(&guild_info_read()), "control: {sent:?}");
        assert!(
            !sent.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
            "{button}: {sent:?}"
        );
    }
}
