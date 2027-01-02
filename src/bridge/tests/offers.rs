use super::head_emojis::{head, listed};
use super::join_requests::{REQUEST, request_post};
use super::player_links::{id, uuid_for};
use super::queries::INFO;
use super::waitlist::{ONE, edited, open_waitlist, sign_up_access, sign_up_ref, state};
use super::*;

pub(super) const DAY: Duration = Duration::from_secs(86_400);
// connected_core starts 2 seconds after the wall clock of settings(), and the offer lasts a day.
pub(super) const OFFER_END: &str = "<t:1700086402:f>";
pub(super) const SERVER_ICON: &str = "https://cdn.discordapp.com/icons/800/a.png";
// From research of Hypixel's reply to an invite, not captured.
pub(super) const INVITED: &str =
    "You invited [VIP] Steve to your guild. They have 5 minutes to accept.";

pub(super) fn dm_ref() -> MessageRef {
    MessageRef {
        channel: id(70),
        message: id(71),
    }
}

// The access of the server with an icon, where the bot can post in the sign-up channel or not.
pub(super) fn server_access(can_post: bool) -> Event {
    bot_access(BotAccess {
        channels: [(id(super::waitlist::SIGN_UP_CHANNEL), can_post)].into(),
        icon: Some(SERVER_ICON.into()),
        ..BotAccess::default()
    })
}

pub(super) fn open_server() -> Button {
    Button {
        id: "https://discord.com/channels/800".into(),
        label: "Open the Discord server",
        kind: ButtonKind::Link,
        emoji: None,
        disabled: false,
    }
}

fn offer_buttons() -> Vec<Button> {
    let button = |id: &str, label, kind| Button {
        id: id.into(),
        label,
        kind,
        emoji: None,
        disabled: false,
    };
    vec![
        button("offer:invite", "Send the invite again", ButtonKind::Grey),
        button("offer:later", "Later", ButtonKind::Grey),
        button("offer:decline", "No thanks", ButtonKind::Red),
        open_server(),
    ]
}

fn offer_dm() -> Action {
    offer_dm_with("", Some(SERVER_ICON))
}

fn offer_dm_with(head: &str, icon: Option<&str>) -> Action {
    untagged_post(Post::Dm {
        member: id(8),
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(GREEN),
            head: icon.map(|icon| CardHead::Picture(icon.into())),
            waits: None,
            sections: vec![
                "### 🎟️ A slot in Quiet Harbor Lanterns is yours\nIt is free for you until <t:1700086402:f>, <t:1700086402:R>.".into(),
                format!(
                    "Hybridge invited {head}**Steve**. Accept it in the game within 5 minutes of logging in, or run `/guild join Quiet Harbor Lanterns`."
                ),
                "-# Press Later to go back to the end of the waitlist, or No thanks to leave it.".into(),
            ],
            buttons: offer_buttons(),
        },
    })
}

// The DM once the offer ended, with only the link button.
pub(super) fn ended_dm(heading: &str, text: &str, color: u32) -> Card {
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(color),
        head: Some(CardHead::Picture(SERVER_ICON.into())),
        waits: None,
        sections: vec![format!("### 🎟️ {heading}\n{text}")],
        buttons: vec![open_server()],
    }
}

pub(super) fn expired_dm(guild: &str) -> Action {
    last_edit(ended_dm(
        &format!("Your slot in {guild} expired"),
        "You didn't join within 24 hours. If you still want to join, press Join on the sign-up message.",
        RED,
    ))
}

// The adapter turns off the buttons of a last edit, and a link button stays on.
pub(super) fn last_edit(card: Card) -> Action {
    Action::EditMessage {
        message: dm_ref(),
        card,
        enabled: false,
        pings: Vec::new(),
    }
}

pub(super) fn offer(left: Duration, dm: Option<MessageRef>) -> Offer {
    Offer {
        member: id(8),
        uuid: STEVE,
        left,
        dm,
    }
}

pub(super) fn saved_offers(queue: &[u64], offers: Vec<Offer>) -> Action {
    Action::Save(Part::Waitlist(WaitlistState {
        offers,
        ..state(queue, Some(sign_up_ref()))
    }))
}

// The member with the ID 8 or 9 got an offer, or theirs ended, `at` seconds after the tests' wall
// start.
pub(super) fn slot_offered(player: (&str, PlayerUuid), member: u64, at: u64) -> Action {
    let member = format!("<@{member}>");
    let until = format!("<t:{}:f>", 1_700_000_000 + 86_400 + at);
    let facts = [
        ("Player", player.0),
        ("Member", member.as_str()),
        ("Until", until.as_str()),
    ];
    log_entry("🚪", "Slot offered", GREEN, Some(player.1), &facts, at)
}

pub(super) fn offer_ended(player: &str, member: u64, why: &str, at: u64) -> Action {
    let member = format!("<@{member}>");
    let facts = [("Player", player), ("Member", &member), ("Reason", why)];
    log_entry("🚪", "Offer ended", YELLOW, Some(STEVE), &facts, at)
}

pub(super) fn ended(why: &str, at: u64) -> Action {
    offer_ended("Steve", 8, why, at)
}

pub(super) fn invite_failed(player: &str, why: &str, at: u64) -> Action {
    let facts = [("Player", player), ("Until", OFFER_END), ("Reason", why)];
    let header = "Invite for an offer failed";
    let card = log_card("❌", header, RED, Some(STEVE), &facts, at);
    log_alert(AlertKind::OfferInviteFailed, card)
}

pub(super) fn not_delivered(player: &str, at: u64) -> Action {
    let facts = [
        ("Player", player),
        ("Member", "<@8>"),
        ("Until", OFFER_END),
        ("What to do", "Tell the member that they have a slot."),
    ];
    let card = log_card("❌", "Offer not delivered", RED, Some(STEVE), &facts, at);
    log_alert(AlertKind::OfferDmFailed, card)
}

// The captured /g info of the test guild, with a guild that has room for one more.
pub(super) fn info(members: &str) -> Vec<Event> {
    INFO.iter()
        .map(|text| line(&text.replace("Members: 1/125", members)))
        .collect()
}

pub(super) fn feed(core: &mut Core, events: Vec<Event>, now: Instant) -> Vec<Action> {
    events
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect()
}

pub(super) fn queued(queue: &[u64]) -> (Settings, Kept) {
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
pub(super) fn core_with_offer() -> (Core, Instant) {
    let (core, now, _) = core_with_offer_dm();
    (core, now)
}

// With the actions that hold the DM of the offer. Hypixel answers the login's member list
// first, and the read of the permissions and the guild info go out before the invite.
pub(super) fn core_with_offer_dm() -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(queued(&[8, 9]));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(server_access(true), now);
    feed_online_list(&mut core, now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    let read = now + Duration::from_secs(1);
    core.handle(Event::Tick, read);
    all_permissions(&mut core, read);
    let info_read = now + Duration::from_secs(2);
    core.handle(Event::Tick, info_read);
    core.handle(guild_info_packet(), info_read);
    core.handle(Event::Tick, now + Duration::from_secs(3));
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
    core.handle(server_access(true), now);
    feed_online_list(&mut core, now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    let sent = posted(&dm, Some(dm_ref()));
    assert_eq!(
        untagged(dm),
        [
            offer_dm(),
            slot_offered(("Steve", STEVE), 8, 2),
            // The offer takes the UUID of the link.
            saved_offers(&[9], vec![offer(DAY, None)]),
            edited(ONE, "**1** player is waiting."),
        ]
    );
    // The read of the permissions that the member list started goes first.
    let read = now + Duration::from_secs(1);
    assert_eq!(
        sends(core.handle(Event::Tick, read)),
        [super::own_permissions::read_sent()]
    );
    all_permissions(&mut core, read);
    let info_read = now + Duration::from_secs(2);
    assert_eq!(
        sends(core.handle(Event::Tick, info_read)),
        [guild_info_read()]
    );
    core.handle(guild_info_packet(), info_read);
    let invited = now + Duration::from_secs(3);
    assert_eq!(
        sends(core.handle(Event::Tick, invited)),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    assert_eq!(
        core.handle(sent, invited),
        [saved_offers(
            &[9],
            vec![offer(DAY - Duration::from_secs(3), Some(dm_ref()))]
        )]
    );
}

#[test]
fn an_invite_without_an_answer_alerts_the_officers() {
    let (mut core, now) = core_with_offer();
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(13)),
        [invite_failed("Steve", "Hypixel did not answer.", 15)]
    );
}

#[test]
fn an_offer_to_a_player_without_a_known_name_alerts_the_officers_and_invites_nobody() {
    let (settings, mut kept) = queued(&[8]);
    kept.player_names.retain(|name| name.uuid != STEVE);
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Connected(Side::Discord), now);
    feed_online_list(&mut core, now);
    let offered = feed(&mut core, info("Members: 124/125"), now);
    let failed = invite_failed(STEVE.as_str(), "That is not a valid player name.", 2);
    assert!(offered.contains(&failed), "{offered:?}");
    let sent = sends_over_time(&mut core, offered, now);
    assert!(
        !sent.contains(&Action::SendInGame(String::new())),
        "{sent:?}"
    );
}

// The player directory's answer for Steve's name is too old to find his UUID by the name, but
// the offer holds the UUID, so the DM shows his head and asks Mojang nothing.
#[test]
fn the_offer_dm_shows_the_head_of_the_offers_uuid_however_old_the_name() {
    let (settings, mut kept) = queued(&[8, 9]);
    let old = unix_time(1_700_000_000 - 30 * 86_400);
    for name in &mut kept.player_names {
        if [STEVE, ALEX].contains(&name.uuid) {
            name.at = old;
        }
    }
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(sign_up_access(true), now);
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    feed_online_list(&mut core, now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    assert!(
        !dm.iter()
            .any(|action| matches!(action, Action::Fetch(Fetch::UuidOfName(_)))),
        "{dm:?}"
    );
    let steve = head(STEVE, 77).replace('\u{2002}', " ");
    assert_eq!(
        untagged(dm).first(),
        Some(&offer_dm_with(&steve, None)),
        "the server has no icon"
    );
}

// The head starts to upload for a later card, and the DM neither waits for it nor gets an edit.
#[test]
fn the_offer_dm_goes_out_without_a_head_that_is_not_ready() {
    let (mut core, now) = connected_core_with(queued(&[8, 9]));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(server_access(true), now);
    core.handle(listed(&[]), now);
    feed_online_list(&mut core, now);
    let dm = feed(&mut core, info("Members: 124/125"), now);
    assert!(
        (dm.iter())
            .any(|action| matches!(action, Action::UploadHeadEmoji { uuid, .. } if *uuid == STEVE)),
        "{dm:?}"
    );
    let sent = posted(&dm, Some(dm_ref()));
    assert!(untagged(dm).contains(&offer_dm()));
    core.handle(sent, now);
    let uploaded = core.handle(super::head_emojis::uploaded(STEVE, Some(77)), now);
    assert!(
        !(uploaded.iter()).any(|action| matches!(action, Action::EditMessage { .. })),
        "{uploaded:?}"
    );
}

#[test]
fn a_refused_invite_and_a_failed_dm_alert_the_officers() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(1);
    assert_eq!(
        core.handle(line("Your guild is full!"), later),
        [invite_failed(
            "Steve",
            "The guild is full. Make room before the next invite.",
            3
        )]
    );
    assert_eq!(
        core.handle(posted(&dm, None), later),
        [not_delivered("Steve", 3)]
    );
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
                &["-# Linked to <@8>"],
                "⏳ Steve isn't on the waitlist. The free slots are reserved for players with an offer.",
                true
            ),
            STEVE
        )]
    );
}

// Steve (8) got banned while he waited, so the slot goes to Alex (9).
#[test]
fn a_banned_player_gets_no_offer() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = queued(&[8, 9]);
        let bans = vec![super::bans::ban("griefing", None)];
        (settings, Kept { bans, ..kept })
    });
    core.handle(Event::Connected(Side::Discord), now);
    feed_online_list(&mut core, now);
    let actions = feed(&mut core, info("Members: 124/125"), now);
    assert!(
        actions.contains(&slot_offered(("Alex", ALEX), 9, 2)),
        "{actions:?}"
    );
}

// After a long stop, the first member list holds Steve's name as pending until Mojang answers,
// and Hypixel answers the guild info first. Steve joined while the bridge was offline.
#[test]
fn a_queued_player_whose_listed_name_waits_for_mojang_gets_no_offer() {
    let (settings, mut kept) = queued(&[8, 9]);
    for name in &mut kept.player_names {
        if name.uuid == STEVE {
            name.at = unix_time(1_700_000_000 - 15 * 86_400);
        }
    }
    let (mut core, now) = ready_core_with((settings, kept));
    let actions = feed(&mut core, super::bans::steve_a_member(), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let actions = feed(&mut core, info("Members: 124/125"), now);
    assert_eq!(
        without_saves(actions),
        [],
        "no offer while Steve's name waits"
    );
    let mojang = fetched(
        Fetch::UuidOfName("steve".into()),
        super::player_links::MOJANG_STEVE,
    );
    let mut actions = core.handle(mojang, now);
    actions.extend(sends_over_time(&mut core, Vec::new(), now));
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Post { .. }))
            && !actions.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
        "{actions:?}"
    );
    // Steve is in the guild and leaves the queue, and the slot goes to Alex. The read of the
    // permissions and of the guild info that the member list started answer first.
    assert_eq!(
        sends(actions),
        [
            super::own_permissions::read_sent(),
            guild_info_read(),
            guild_info_read()
        ]
    );
    let later = now + Duration::from_secs(5);
    all_permissions(&mut core, later);
    core.handle(guild_info_packet(), later);
    let actions = feed(&mut core, info("Members: 124/125"), later);
    assert!(
        actions.contains(&slot_offered(("Alex", ALEX), 9, 7)),
        "{actions:?}"
    );
}

// Steve's listed name waits for Mojang, which fails. The hourly check of the free slots asks
// for a new member list, which looks the name up again.
#[test]
fn a_failed_lookup_of_a_listed_name_is_asked_again_with_a_new_member_list() {
    let (settings, mut kept) = queued(&[8, 9]);
    for name in &mut kept.player_names {
        if name.uuid == STEVE {
            name.at = unix_time(1_700_000_000 - 15 * 86_400);
        }
    }
    let (mut core, now) = ready_core_with((settings, kept));
    feed(&mut core, super::bans::steve_a_member(), now);
    feed(&mut core, info("Members: 124/125"), now);
    let failed = fetched_with_limit(Fetch::UuidOfName("steve".into()), 500, "", None);
    let actions = core.handle(failed, now);
    let actions = sends_over_time(&mut core, actions, now);
    assert!(
        !actions.contains(&Action::SendInGame(format!("g invite {STEVE}"))),
        "{actions:?}"
    );
    all_permissions(&mut core, now + Duration::from_secs(6));
    core.handle(guild_info_packet(), now + Duration::from_secs(6));
    let later = now + Duration::from_secs(3601);
    let actions = core.handle(Event::Tick, later);
    let actions = sends_over_time(&mut core, actions, later);
    assert!(actions.contains(&guild_info_read()), "{actions:?}");
    let actions = feed(&mut core, info("Members: 124/125"), later);
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [Action::SendInGame("g members".into())],
        "the held queue asks for a new member list"
    );
    let actions = feed(&mut core, super::bans::steve_a_member(), later);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let mojang = fetched(
        Fetch::UuidOfName("steve".into()),
        super::player_links::MOJANG_STEVE,
    );
    let actions = core.handle(mojang, later);
    let actions = sends_over_time(&mut core, actions, later);
    assert!(actions.contains(&guild_info_read()), "{actions:?}");
    let last = later + Duration::from_secs(6);
    let actions = feed(&mut core, info("Members: 124/125"), last);
    assert!(
        actions.contains(&slot_offered(("Alex", ALEX), 9, 3609)),
        "{actions:?}"
    );
}

// No player has the listed name now, so the name is an old one of a member who renamed, and
// it can't be the name of a player who waits.
#[test]
fn a_listed_name_that_no_player_has_holds_no_offer() {
    let (settings, mut kept) = queued(&[8, 9]);
    for name in &mut kept.player_names {
        if name.uuid == STEVE {
            name.at = unix_time(1_700_000_000 - 15 * 86_400);
        }
    }
    let (mut core, now) = ready_core_with((settings, kept));
    feed(&mut core, super::bans::steve_a_member(), now);
    feed(&mut core, info("Members: 124/125"), now);
    let actions = core.handle(no_player("steve"), now);
    let actions = sends_over_time(&mut core, actions, now);
    assert!(actions.contains(&guild_info_read()), "{actions:?}");
    let later = now + Duration::from_secs(6);
    all_permissions(&mut core, later);
    core.handle(guild_info_packet(), later);
    let actions = feed(&mut core, info("Members: 124/125"), later);
    assert!(
        actions.contains(&slot_offered(("Steve", STEVE), 8, 8)),
        "{actions:?}"
    );
}
