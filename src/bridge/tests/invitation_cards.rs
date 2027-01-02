// The card of an invitation from its post to its end.
use super::invitation_names::NOT_INVITED;
use super::invitations::{
    INVITATION, OFFLINE_INVITATIONS, OUTSIDE_GUILD, admin_press, was_in_a_guild,
};
use super::join_requests::edits;
use super::moderation::{button_interaction, officer_slash};
use super::mojang_limits::limit;
use super::player_links::{MOJANG_STEVE, directory_knows};
use super::unnamed_request_cards::mojang;
use super::*;

const STEVE_ACCEPT: &str = "invitation-accept:Steve:Steve:MyGuild";
pub(super) const OFFLINE: &str = "Sent while the bridge account was offline";

const CARD: MessageRef = MessageRef {
    channel: LOG_CHANNEL,
    message: NonZeroU64::new(80).unwrap(),
};
const SECOND: MessageRef = MessageRef {
    channel: LOG_CHANNEL,
    message: NonZeroU64::new(81).unwrap(),
};

const MINUTE: Duration = Duration::from_secs(60);
const EXPIRY: Duration = Duration::from_secs(300);

// The seconds are those after the tests' wall start.
pub(super) fn invited_by(inviter: &str, until: u64) -> String {
    format!(
        "Invited by {inviter} · Expires <t:{}:R>",
        1_700_000_000 + until
    )
}

fn card(color: u32, section: String) -> Card {
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(color),
        head: None,
        waits: None,
        sections: vec![section],
        buttons: Vec::new(),
    }
}

pub(super) fn open_card(button: &str, guild: &str, small: &str) -> Card {
    let section = format!(
        "### {guild} invited the bridge account\nPress Accept only if this is your guild, because the bridge account then joins it.\n-# {small}"
    );
    Card {
        buttons: vec![Button {
            id: button.into(),
            label: "Accept",
            kind: ButtonKind::Green,
            emoji: None,
            disabled: false,
        }],
        ..card(YELLOW, section)
    }
}

pub(super) fn invitation_alert(card: Card) -> Action {
    Action::Alert {
        tag: Some(PostTag::default()),
        channel: Some(LOG_CHANNEL),
        kind: AlertKind::Invitation,
        role: None,
        card,
    }
}

fn steves_card() -> Card {
    open_card(STEVE_ACCEPT, "MyGuild", &invited_by("[MVP++] Steve", 302))
}

fn expired_card(guild: &str, inviter: &str, at: u64) -> Card {
    let at = 1_700_000_000 + at;
    card(
        RED,
        format!(
            "### The invitation from {guild} expired\n-# Invited by {inviter} · Expired <t:{at}:R>"
        ),
    )
}

fn joined_card(guild: &str, small: &str) -> Card {
    let section = format!("### The bridge account joined {guild}\n-# {small}");
    card(GREEN, section)
}

fn with_head(card: Card) -> Card {
    Card {
        head: Some(CardHead::Thumbnail(STEVE)),
        ..card
    }
}

fn edit(message: MessageRef, card: Card, enabled: bool) -> Action {
    Action::EditMessage {
        message,
        card,
        enabled,
        pings: Vec::new(),
    }
}

fn ended(message: MessageRef, card: Card) -> Action {
    edit(message, card, false)
}

fn steve_expired(message: MessageRef) -> Action {
    ended(message, expired_card("MyGuild", "[MVP++] Steve", 302))
}

fn steve_joined(message: MessageRef) -> Action {
    ended(message, joined_card("MyGuild", "Invited by [MVP++] Steve"))
}

fn named(tag: PostTag, message: Option<MessageRef>) -> Event {
    Event::Posted { tag, message }
}

fn from_alex() -> Event {
    line(
        &INVITATION
            .replace("[MVP++] Steve", "Alex")
            .replace("accept Steve", "accept Alex")
            .replace("MyGuild", "Other Guild"),
    )
}

fn outside_core() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    core.handle(line(OUTSIDE_GUILD), now);
    (core, now)
}

// Discord named the message of Steve's invitation.
fn posted_card() -> (Core, Instant) {
    let (mut core, now) = outside_core();
    invited(&mut core, line(INVITATION), CARD, now);
    (core, now)
}

fn invited(core: &mut Core, invitation: Event, message: MessageRef, now: Instant) {
    let post = core.handle(invitation, now);
    assert_eq!(edits(core.handle(posted(&post, Some(message)), now)), []);
}

#[test]
fn the_card_names_the_inviter_with_their_hypixel_rank_and_the_button_without_it() {
    let cases = [
        ("[MVP++] Steve", "Steve", "[MVP++] Steve"),
        ("Steve", "Steve", "Steve"),
        ("[VIP+] Big_Steve_", "Big_Steve_", "[VIP+] Big\\_Steve\\_"),
    ];
    for (inviter, name, shown) in cases {
        let (mut core, now) = outside_core();
        let invitation = INVITATION.replace("[MVP++] Steve", inviter);
        let actions = untagged(core.handle(line(&invitation), now));
        let button = format!("invitation-accept:Steve:{name}:MyGuild");
        let small = invited_by(shown, 302);
        assert_eq!(
            actions[0],
            invitation_alert(open_card(&button, "MyGuild", &small)),
            "{inviter}"
        );
    }
}

#[test]
fn the_button_the_game_line_and_the_audit_entry_have_only_the_names() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(INVITATION), now);
    let button = actions.iter().find_map(|action| match action {
        Action::Alert { card, .. } => Some(card.buttons[0].id.as_str()),
        _ => None,
    });
    assert_eq!(button, Some(STEVE_ACCEPT));
    let pressed = core.handle(admin_press(), now);
    assert_eq!(
        sends_over_time(&mut core, pressed, now),
        [Action::SendInGame("g accept Steve".into())]
    );
    let answered = core.handle(you_joined(), now + MINUTE / 6);
    let entry = entry_at(
        "Invitation accepted",
        "You joined MyGuild!",
        GREEN,
        None,
        &[("Inviter", "Steve"), ("Guild", "MyGuild"), ("By", "<@7>")],
        12,
    );
    assert!(answered.contains(&entry), "{answered:?}");
}

#[test]
fn an_inviter_whom_the_directory_knows_has_their_head_at_once() {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..was_in_a_guild()
    });
    assert_eq!(
        untagged(core.handle(line(INVITATION), now)),
        [invitation_alert(with_head(steves_card()))]
    );
}

// The hint can name the Guild Master.
#[test]
fn the_head_is_the_inviters_and_not_that_of_the_name_in_the_hint() {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..was_in_a_guild()
    });
    let invitation = INVITATION.replace("[MVP++] Steve", "[VIP] Alex");
    let small = invited_by("[VIP] Alex", 302);
    let button = "invitation-accept:Steve:Alex:MyGuild";
    assert_eq!(
        untagged(core.handle(line(&invitation), now)),
        [
            invitation_alert(open_card(button, "MyGuild", &small)),
            Action::Fetch(Fetch::UuidOfName("alex".into())),
        ]
    );
}

#[test]
fn the_card_gets_the_head_once_mojang_names_the_inviter_and_keeps_it_at_the_end() {
    let (mut core, now) = posted_card();
    let edited = edits(core.handle(mojang(200), now));
    assert_eq!(edited, [edit(CARD, with_head(steves_card()), true)]);
    let expired = with_head(expired_card("MyGuild", "[MVP++] Steve", 302));
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [ended(CARD, expired)]
    );
}

#[test]
fn a_head_that_comes_before_the_message_id_shows_once_discord_names_the_message() {
    let (mut core, now) = outside_core();
    let post = core.handle(line(INVITATION), now);
    assert_eq!(edits(core.handle(mojang(200), now)), []);
    assert_eq!(
        core.handle(posted(&post, Some(CARD)), now),
        [edit(CARD, with_head(steves_card()), true)]
    );
}

#[test]
fn a_failed_lookup_leaves_the_card_without_a_head_until_a_later_one_finds_the_name() {
    for status in [404, 500] {
        let (mut core, now) = posted_card();
        assert_eq!(edits(core.handle(mojang(status), now)), [], "{status}");
        // The answer to an officer's command names Steve.
        core.handle(officer_slash("unban", &["Steve"], "t1"), now + MINUTE);
        assert_eq!(
            edits(core.handle(mojang(200), now + MINUTE)),
            [edit(CARD, with_head(steves_card()), true)],
            "{status}"
        );
    }
}

#[test]
fn a_name_that_comes_after_the_end_changes_nothing() {
    let (mut core, now) = posted_card();
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
    assert_eq!(edits(core.handle(mojang(200), now + EXPIRY)), []);

    let (mut core, now) = posted_card();
    assert_eq!(edits(core.handle(you_joined(), now)), [steve_joined(CARD)]);
    assert_eq!(edits(core.handle(mojang(200), now)), []);

    // No tick came between the end and the name.
    let (mut core, now) = posted_card();
    assert_eq!(
        edits(core.handle(mojang(200), now + EXPIRY)),
        [steve_expired(CARD)]
    );
}

// The limit ends the wait of the officer who asked for the same name.
#[test]
fn a_mojang_limit_does_not_drop_the_lookup_of_the_inviter() {
    let (mut core, now) = posted_card();
    core.handle(officer_slash("unban", &["Steve"], "t1"), now);
    let steve = Fetch::UuidOfName("steve".into());
    core.handle(limit(steve.clone(), 120), now);
    let after = core.handle(Event::Tick, now + 2 * MINUTE);
    assert!(after.contains(&Action::Fetch(steve.clone())), "{after:?}");
    assert_eq!(
        edits(core.handle(fetched(steve, MOJANG_STEVE), now + 2 * MINUTE)),
        [edit(CARD, with_head(steves_card()), true)]
    );
}

#[test]
fn the_card_expires_after_five_minutes() {
    let (mut core, now) = posted_card();
    let before = now + EXPIRY - Duration::from_secs(1);
    assert_eq!(edits(core.handle(Event::Tick, before)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
    assert_eq!(edits(core.handle(Event::Tick, now + 2 * EXPIRY)), []);
    assert_eq!(
        edits(core.handle(you_joined(), now + 2 * EXPIRY)),
        [],
        "a join after the end"
    );
}

#[test]
fn a_join_line_after_the_five_minutes_finds_the_card_expired() {
    let (mut core, now) = posted_card();
    assert_eq!(
        edits(core.handle(you_joined(), now + EXPIRY)),
        [steve_expired(CARD)]
    );
}

#[test]
fn a_card_that_discord_names_after_its_end_shows_how_it_ended() {
    let ends = [
        (Event::Tick, EXPIRY, steve_expired(CARD)),
        (you_joined(), MINUTE, steve_joined(CARD)),
    ];
    for (end, after, shown) in ends {
        let (mut core, now) = outside_core();
        let post = core.handle(line(INVITATION), now);
        assert_eq!(edits(core.handle(end, now + after)), []);
        assert_eq!(
            edits(core.handle(posted(&post, Some(CARD)), now + after)),
            [shown]
        );
    }
}

#[test]
fn a_join_of_the_guild_ends_its_card_at_once() {
    let (mut core, now) = posted_card();
    let joined = core.handle(you_joined(), now + EXPIRY - Duration::from_secs(1));
    assert_eq!(edits(joined), [steve_joined(CARD)]);
    // Before the member list of the guild came.
    assert_eq!(edits(core.handle(Event::Tick, now + EXPIRY)), []);
    let listed = feed_online_list(&mut core, now + EXPIRY);
    assert_eq!(edits(listed), []);
}

#[test]
fn a_join_of_another_guild_leaves_the_card_open_until_it_expires() {
    for listed in [false, true] {
        let (mut core, now) = outside_core();
        invited(&mut core, from_alex(), CARD, now);
        assert_eq!(edits(core.handle(you_joined(), now + MINUTE)), []);
        if listed {
            let list = feed_online_list(&mut core, now + MINUTE);
            assert_eq!(edits(list), []);
        }
        assert_eq!(
            edits(core.handle(Event::Tick, now + EXPIRY)),
            [ended(CARD, expired_card("Other Guild", "Alex", 302))],
            "listed: {listed}"
        );
    }
}

#[test]
fn a_join_notification_without_a_guild_ends_no_card() {
    let (mut core, now) = posted_card();
    assert_eq!(edits(core.handle(line(ACCOUNT_JOINED), now)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
}

#[test]
fn invitations_from_two_guilds_end_one_by_one() {
    let (mut core, now) = posted_card();
    invited(&mut core, from_alex(), SECOND, now + MINUTE);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY + MINUTE)),
        [ended(SECOND, expired_card("Other Guild", "Alex", 362))]
    );
}

#[test]
fn a_join_ends_only_the_card_of_its_guild() {
    let (mut core, now) = posted_card();
    invited(&mut core, from_alex(), SECOND, now);
    assert_eq!(edits(core.handle(you_joined(), now)), [steve_joined(CARD)]);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [ended(SECOND, expired_card("Other Guild", "Alex", 302))]
    );
}

#[test]
fn two_invitations_from_one_guild_have_a_card_and_an_end_each() {
    let (mut core, now) = posted_card();
    invited(&mut core, line(INVITATION), SECOND, now + MINUTE);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
    let second = expired_card("MyGuild", "[MVP++] Steve", 362);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY + MINUTE)),
        [ended(SECOND, second)]
    );
}

#[test]
fn a_join_ends_each_card_of_its_guild() {
    let (mut core, now) = posted_card();
    invited(&mut core, line(INVITATION), SECOND, now + MINUTE);
    assert_eq!(
        edits(core.handle(you_joined(), now + MINUTE)),
        [steve_joined(CARD), steve_joined(SECOND)]
    );
    assert_eq!(edits(core.handle(Event::Tick, now + 2 * EXPIRY)), []);
}

// An answer for the same tag would show a card that the core still kept.
fn forgot(core: &mut Core, tag: PostTag, now: Instant) {
    assert_eq!(edits(core.handle(mojang(200), now)), []);
    assert_eq!(edits(core.handle(Event::Tick, now + EXPIRY)), []);
    let late = core.handle(named(tag, Some(CARD)), now + EXPIRY);
    assert_eq!(edits(late), []);
}

#[test]
fn the_core_forgets_a_card_without_a_message_id() {
    let answers: [fn(PostTag) -> Event; 2] = [|tag| named(tag, None), Event::PostedWithoutId];
    for answer in answers {
        let (mut core, now) = outside_core();
        let tag = tag_of(&core.handle(line(INVITATION), now));
        assert_eq!(edits(core.handle(answer(tag), now)), []);
        forgot(&mut core, tag, now);
    }
}

#[test]
fn the_core_forgets_a_card_whose_message_somebody_deleted() {
    let (mut core, now) = posted_card();
    invited(&mut core, from_alex(), SECOND, now);
    core.handle(Event::MessagesDeleted(vec![CARD.message]), now);
    assert_eq!(edits(core.handle(mojang(200), now)), []);
    assert_eq!(edits(core.handle(you_joined(), now)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [ended(SECOND, expired_card("Other Guild", "Alex", 302))],
        "control: the other card"
    );
}

#[test]
fn a_press_leaves_the_card_open_until_its_end() {
    let (mut core, now) = posted_card();
    let pressed = core.handle(admin_press(), now);
    assert_eq!(edits(pressed), []);
    let refused = core.handle(line(NOT_INVITED), now + MINUTE / 12);
    let answers = |action: &Action| matches!(action, Action::EditResponse { interaction, .. } if *interaction == button_interaction("b1"));
    assert!(refused.iter().any(answers), "{refused:?}");
    assert_eq!(edits(refused), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [steve_expired(CARD)]
    );
}

// The name of the hint can be the Guild Master's.
#[test]
fn an_invitation_from_while_offline_names_nobody_and_only_a_join_ends_it() {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..was_in_a_guild()
    });
    let actions = core.handle(line(OFFLINE_INVITATIONS), now);
    let tags: Vec<PostTag> = (actions.iter())
        .filter_map(|action| match action {
            Action::Alert { tag, .. } => *tag,
            _ => None,
        })
        .collect();
    let other = "invitation-accept:Alex_2:Alex_2:Other Guild";
    assert_eq!(
        untagged(actions),
        [
            invitation_alert(open_card(STEVE_ACCEPT, "MyGuild", OFFLINE)),
            invitation_alert(open_card(other, "Other Guild", OFFLINE)),
        ]
    );
    let [first, second] = tags[..] else {
        panic!("{tags:?}");
    };
    core.handle(named(first, Some(CARD)), now);
    core.handle(named(second, Some(SECOND)), now);
    assert_eq!(edits(core.handle(Event::Tick, now + 2 * EXPIRY)), []);
    assert_eq!(
        edits(core.handle(you_joined(), now + 2 * EXPIRY)),
        [ended(CARD, joined_card("MyGuild", OFFLINE))]
    );
    assert_eq!(edits(core.handle(Event::Tick, now + 4 * EXPIRY)), []);
}

fn logged_only(actions: &[Action]) -> PostTag {
    let alert = actions.iter().find_map(|action| match action {
        Action::Alert {
            tag: Some(tag),
            channel: None,
            kind: AlertKind::Invitation,
            ..
        } => Some(*tag),
        _ => None,
    });
    alert.unwrap_or_else(|| panic!("{actions:?}"))
}

#[test]
fn without_a_log_channel_the_invitation_is_only_logged() {
    let start = (settings().with_log_channel(None), was_in_a_guild());
    let (mut core, now) = ready_core_with(start);
    let tag = logged_only(&core.handle(line(INVITATION), now));
    core.handle(named(tag, None), now);
    forgot(&mut core, tag, now);
}

#[test]
fn after_the_bot_was_removed_from_the_server_the_invitation_is_only_logged() {
    let (mut core, now) = core_with_bot_access(Kept {
        bridge_server: Some(SERVER),
        ..was_in_a_guild()
    });
    core.handle(Event::RemovedFromServer(SERVER), now);
    let tag = logged_only(&core.handle(line(INVITATION), now));
    core.handle(named(tag, None), now);
    // Without the server, no edit could go out.
    core.handle(bot_has_role_sync_permissions(), now);
    forgot(&mut core, tag, now);
}

#[test]
fn a_card_from_before_a_restart_still_accepts() {
    let (mut core, now) = outside_core();
    let pressed = core.handle(admin_press(), now);
    assert!(
        pressed.contains(&Action::SendInGame("g accept Steve".into())),
        "{pressed:?}"
    );
    let joined = core.handle(you_joined(), now);
    assert_eq!(edits(joined), []);
}

// Both with the head of Steve, who sent the invitation.
pub(super) fn open_and_expired() -> (Card, Card) {
    let (mut core, now) = posted_card();
    let mut shown = core.handle(mojang(200), now);
    shown.extend(core.handle(Event::Tick, now + EXPIRY));
    let mut cards = shown.into_iter().filter_map(|action| match action {
        Action::EditMessage { card, .. } => Some(card),
        _ => None,
    });
    let card = cards.next().expect("the card with the head");
    (card, cards.next().expect("the expired card"))
}
