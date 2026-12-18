use super::auto_links::{id, press, uuid_for};
use super::head_emojis::{head, listed};
use super::join_requests::{JOINED, NOT_BANNED, REQUEST, request_post};
use super::queries::INFO;
use super::waitlist::{ONE, TWO, edited, open_waitlist, private, refused, sign_up_ref, state};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);
// connected_core starts 2 seconds after the wall clock of settings(), and the offer lasts a day.
const OFFER_END: &str = "<t:1700086402:f>";
// From research of Hypixel's reply to an invite, not captured.
const INVITED: &str = "You invited [VIP] Steve to your guild. They have 5 minutes to accept.";

fn dm_ref() -> MessageRef {
    MessageRef {
        channel: id(70),
        message: id(71),
    }
}

fn offer_buttons() -> Vec<Button> {
    vec![
        Button {
            id: "offer:invite".into(),
            label: "Send the invite again",
            danger: false,
        },
        Button {
            id: "offer:later".into(),
            label: "Later",
            danger: false,
        },
        Button {
            id: "offer:decline".into(),
            label: "No thanks",
            danger: true,
        },
    ]
}

fn offer_dm() -> Action {
    offer_dm_with("")
}

// The heading's marks come before the head.
fn offer_dm_with(head: &str) -> Action {
    untagged_post(Post::Dm {
        member: id(8),
        card: Card {
            color: GREEN,
            head: None,
            sections: vec![
                format!(
                    "## {head}🎟️ A slot is yours\nA slot in **TEST Guild Pls Ignore** is free for you until {OFFER_END}."
                ),
                "Hybridge invited **Steve** to the guild. Accept the invite in the game within 5 minutes after you come online, or run `/guild join TEST Guild Pls Ignore`.".into(),
                "Press **Later** to go back to the end of the waitlist, or **No thanks** to leave it.".into(),
            ],
            buttons: offer_buttons(),
        },
    })
}

// The offer DM after the offer ended, with Steve's head by the UUID that the offer found.
fn offer_card(text: &str, color: u32, buttons: Vec<Button>) -> Card {
    Card {
        color,
        head: None,
        sections: vec![format!("## 🎟️ Waitlist offer\n{text}")],
        buttons,
    }
}

fn offer(left: Duration, dm: Option<MessageRef>) -> Offer {
    Offer {
        member: id(8),
        uuid: STEVE,
        left,
        dm,
    }
}

fn saved_offers(queue: &[u64], offers: Vec<Offer>) -> Action {
    Action::Save(Part::Waitlist(WaitlistState {
        offers,
        ..state(queue, Some(sign_up_ref()))
    }))
}

fn audit(text: &str, color: u32) -> Action {
    audited(titled("Waitlist", text, color, &[]))
}

fn ended(how: &str) -> Action {
    audit(
        &format!("The offer of <@8> (Steve) ended, because {how}."),
        YELLOW,
    )
}

// The captured /g info of the test guild, with a guild that has room for one more.
fn info(members: &str) -> Vec<Event> {
    INFO.iter()
        .map(|text| line(&text.replace("Members: 1/125", members)))
        .collect()
}

fn feed(core: &mut Core, events: Vec<Event>, now: Instant) -> Vec<Action> {
    events
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect()
}

fn queued(queue: &[u64]) -> (Settings, Kept) {
    let (settings, kept) = open_waitlist();
    (
        settings,
        Kept {
            waitlist: state(queue, Some(sign_up_ref())),
            ..kept
        },
    )
}

// Steve (8) and Alex (9) wait, and the login read the guild info with one free slot.
fn core_with_offer() -> (Core, Instant) {
    let (core, now, _) = core_with_offer_dm();
    (core, now)
}

// With the actions that hold the DM of the offer.
fn core_with_offer_dm() -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(queued(&[8, 9]));
    core.handle(Event::Connected(Side::Discord), now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    (core, now, dm)
}

#[test]
fn a_free_slot_gives_the_first_player_an_offer() {
    let (mut core, now) = connected_core_with(queued(&[8, 9]));
    assert_eq!(
        sends(core.handle(Event::Tick, now)),
        [Action::SendInGame("g info".into())],
        "each login reads the guild info"
    );
    let dm = feed(&mut core, info("Members: 124/125"), now);
    let sent = posted(&dm, Some(dm_ref()));
    assert_eq!(
        untagged(dm),
        [
            offer_dm(),
            audit(
                &format!("Offered <@8> (Steve) a slot until {OFFER_END}."),
                GREEN
            ),
            // The offer takes the UUID of the link.
            saved_offers(&[9], vec![offer(DAY, None)]),
            edited(ONE, "1 player is waiting."),
        ]
    );
    assert_eq!(
        sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
        [Action::SendInGame("g invite Steve".into())]
    );
    assert_eq!(
        core.handle(sent, now + Duration::from_secs(1)),
        [saved_offers(
            &[9],
            vec![offer(DAY - Duration::from_secs(1), Some(dm_ref()))]
        )]
    );
}

#[test]
fn a_full_guild_makes_no_offer() {
    let (mut core, now) = connected_core_with(queued(&[8]));
    core.handle(Event::Tick, now);
    assert_eq!(feed(&mut core, info("Members: 125/125"), now), []);
    let (mut core, now) = core_with_offer();
    core.handle(
        line("[VIP] Alex left the guild!"),
        now + Duration::from_secs(2),
    );
    let actions = feed(
        &mut core,
        info("Members: 124/125"),
        now + Duration::from_secs(3),
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Post { .. })),
        "the offer holds the only free slot: {actions:?}"
    );
}

#[test]
fn an_invite_without_an_answer_alerts_the_officers() {
    let (mut core, now) = core_with_offer();
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(11)),
        [alert(
            &format!(
                "Hybridge could not invite Steve for their waitlist offer. Hypixel did not answer. The offer still holds the slot until {OFFER_END}."
            ),
            YELLOW
        )]
    );
}

// The player directory's answer for Steve's name is too old to find his UUID by the name, but
// the offer holds the UUID, so the DM shows his head and asks Mojang nothing.
#[test]
fn the_offer_dm_shows_the_head_of_the_offers_uuid_however_old_the_name() {
    let (settings, kept) = queued(&[8, 9]);
    let old = unix_time(1_700_000_000 - 30 * 86_400);
    let kept = Kept {
        player_names: ["Steve", "Alex"]
            .into_iter()
            .map(|name| PlayerName {
                uuid: uuid_for(name),
                name: name.into(),
                at: old,
            })
            .collect(),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    assert!(
        !dm.iter()
            .any(|action| matches!(action, Action::Fetch(Fetch::UuidOfName(_)))),
        "{dm:?}"
    );
    assert_eq!(untagged(dm).first(), Some(&offer_dm_with(&head(STEVE, 77))));
}

#[test]
fn a_refused_invite_and_a_failed_dm_alert_the_officers() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(1);
    assert_eq!(
        core.handle(line("Your guild is full!"), later),
        [alert(
            &format!(
                "Hybridge could not invite Steve for their waitlist offer. The guild is full. Make room before the next invite. The offer still holds the slot until {OFFER_END}."
            ),
            RED
        )]
    );
    assert_eq!(
        core.handle(posted(&dm, None), later),
        [alert(
            &format!(
                "Hybridge could not send <@8> a DM about their waitlist offer. Tell them that Steve has a slot until {OFFER_END}."
            ),
            RED
        )]
    );
}

#[test]
fn the_offer_holder_is_accepted_at_once_and_the_offer_ends() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(2);
    assert_eq!(core.handle(line(INVITED), later), []);
    assert_eq!(
        core.handle(line(REQUEST), later),
        [Action::SendInGame("g accept Steve".into())],
        "auto-accept is off"
    );
    assert_eq!(
        core.handle(line(JOINED), later),
        [
            audited(titled(
                "Auto-accept",
                "",
                GREEN,
                &[
                    ("Player", "Steve"),
                    ("Reason", "Holds an offer from the waitlist."),
                    ("Reply", JOINED)
                ]
            )),
            ended("they joined the guild"),
            saved_offers(&[9], vec![]),
            // The offer found Steve's UUID, 4 seconds after the wall clock started.
            Action::Save(Part::JoinDates(vec![JoinDate {
                uuid: STEVE,
                joined: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_004),
                celebrated: None,
            }])),
            steve_joined(),
        ]
    );
}

#[test]
fn later_moves_the_player_to_the_end_and_no_thanks_drops_them() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(2);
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
    let actions = core.handle(press("offer:decline", 8), now + Duration::from_secs(2));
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
        core.handle(press("offer:later", 8), now + Duration::from_secs(3)),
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
                    "The offer ended, because 24 hours passed. Press Join on the sign-up message to wait for a slot again.",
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
    let start = now - Duration::from_secs(2);
    assert_eq!(
        core.handle(Event::Tick, start + Duration::from_secs(3599)),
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
    let later = now + Duration::from_secs(2);
    assert_eq!(
        core.handle(press("offer:invite", 8), later),
        [
            private(
                "Hybridge invited Steve again. Accept the invite in the game within 5 minutes after you come online."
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
fn the_waitlist_reads_the_guild_info_when_a_slot_can_open() {
    let hour = Duration::from_secs(3600);
    let cases = [
        (
            "a leave",
            line("[VIP] Alex left the guild!"),
            Duration::ZERO,
            true,
        ),
        (
            "a kick",
            line("[VIP] Alex was kicked from the guild by [MVP+] KRISTIAAAAAAAAAN!"),
            Duration::ZERO,
            true,
        ),
        ("an hour of waiting", Event::Tick, hour, true),
        // The login read went out 2 seconds before now, and the event comes 1 second after now.
        (
            "less than an hour",
            Event::Tick,
            hour - Duration::from_secs(4),
            false,
        ),
        (
            "a chat line",
            line("Guild > [VIP] Alex [Member]: hi"),
            Duration::ZERO,
            false,
        ),
    ];
    for (label, event, wait, read) in cases {
        let (mut core, now) = connected_core_with(queued(&[8]));
        core.handle(Event::Tick, now);
        feed(&mut core, info("Members: 125/125"), now);
        let sent = sends(core.handle(event, now + Duration::from_secs(1) + wait));
        assert_eq!(
            sent.contains(&Action::SendInGame("g info".into())),
            read,
            "{label}"
        );
    }
    let (mut core, now) = connected_core_with({
        let (settings, kept) = queued(&[8]);
        (settings.with_waitlist_channel(None), kept)
    });
    assert!(sends(core.handle(Event::Tick, now)).is_empty(), "closed");
    let channel = super::waitlist::SIGN_UP_CHANNEL.to_string();
    let control = format!("cfg:{}:set:joining.waitlist_channel", super::panel::PANEL);
    core.handle(
        super::panel::input("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let actions = core.handle(
        super::panel::input(&control, &[&channel], &[ADMIN_ROLE], false, "b1"),
        now,
    );
    assert!(
        sends(actions).contains(&Action::SendInGame("g info".into())),
        "the waitlist turned on"
    );
}

#[test]
fn the_waitlist_reads_the_guild_info_when_it_turns_on_with_nobody_waiting() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = queued(&[]);
        (settings.with_waitlist_channel(None), kept)
    });
    core.handle(Event::Tick, now);
    let channel = super::waitlist::SIGN_UP_CHANNEL.to_string();
    let control = format!("cfg:{}:set:joining.waitlist_channel", super::panel::PANEL);
    core.handle(
        super::panel::input("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let actions = core.handle(
        super::panel::input(&control, &[&channel], &[ADMIN_ROLE], false, "b1"),
        now,
    );
    assert_eq!(sends(actions), [Action::SendInGame("g info".into())]);
}

#[test]
fn the_offer_follows_its_holder_to_a_new_name() {
    let (mut core, now) = core_with_offer();
    let later = now + Duration::from_secs(2);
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

// Alex (9) holds an offer, and nobody else waits.
fn alex_holds_an_offer() -> (Settings, Kept) {
    let (settings, kept) = open_waitlist();
    (
        settings.with_auto_accept(true).with_lookups(false),
        Kept {
            waitlist: WaitlistState {
                offers: vec![Offer {
                    member: id(9),
                    uuid: uuid_for("Alex"),
                    left: DAY,
                    dm: None,
                }],
                ..state(&[], Some(sign_up_ref()))
            },
            ..kept
        },
    )
}

#[test]
fn an_open_offer_keeps_its_slot_from_a_player_outside_the_waitlist() {
    let (mut core, now) = connected_core_with(alex_holds_an_offer());
    assert_eq!(
        untagged(core.handle(line(REQUEST), now)),
        [known(
            request_post(
                "Steve",
                &[
                    "🔗 Linked to <@8>.",
                    NOT_BANNED,
                    "⏳ Not on the waitlist, and waitlist offers hold the free slots.",
                ],
                "",
                true
            ),
            STEVE
        )]
    );
}

#[test]
fn an_invite_refused_for_its_permission_stops_the_offers_until_a_day_later() {
    let (mut core, now) = core_with_offer();
    // From Hypixel's rejections of a guild command, not captured.
    core.handle(
        line("You do not have permission to invite players!"),
        now + Duration::from_secs(2),
    );
    let reads =
        |actions: Vec<Action>| sends(actions).contains(&Action::SendInGame("g info".into()));
    let left = line("[VIP] Alex left the guild!");
    assert!(!reads(core.handle(left, now + Duration::from_secs(3))));
    assert!(reads(
        core.handle(Event::Tick, now + DAY + Duration::from_secs(2))
    ));
}
