use super::escaped_officer_names::admin_slash;
use super::expired_requests::{offers_invite, without_button};
use super::join_requests::{CARD, JOINED, NOT_BANNED, NOT_LINKED, REQUEST, edits, without_key};
use super::moderation::officer_slash;
use super::*;

pub(super) fn mojang(status: u16) -> Event {
    let body = if status == 200 {
        super::auto_links::MOJANG_STEVE
    } else {
        ""
    };
    fetched_with_limit(Fetch::UuidOfName("steve".into()), status, body, None)
}

// Steve asks to join, and Mojang answers with this status. Then he joins, and Mojang names him.
fn edits_after_the_join(status: u16) -> Vec<Action> {
    let (settings, kept) = without_key();
    let kept = Kept {
        player_names: Vec::new(),
        ..kept
    };
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(line(REQUEST), now);
    let post = core.handle(mojang(status), now);
    core.handle(posted(&post, Some(CARD)), now);
    let mut joined = core.handle(line(JOINED), now);
    if status != 200 {
        joined.extend(core.handle(mojang(200), now));
    }
    edits(joined)
}

#[test]
fn a_request_card_from_while_mojang_was_down_ends_when_its_player_joins() {
    let says_joined = |edits: &[Action]| {
        edits.iter().any(|edit| {
            matches!(edit, Action::EditMessage { message: CARD, card, .. }
                if card.sections[0].contains("**Steve** joined the guild."))
        })
    };
    let named = edits_after_the_join(200);
    assert!(says_joined(&named), "control: {named:#?}");
    let unnamed = edits_after_the_join(500);
    assert!(says_joined(&unnamed), "{unnamed:#?}");
}

// Mojang was down at Steve's request, so his card has no UUID. The member list shows a guild
// without him.
pub(super) fn unnamed_card() -> (Core, Instant) {
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    unnamed_request(&mut core, CARD, now);
    (core, now)
}

pub(super) fn unnamed_request(core: &mut Core, message: MessageRef, now: Instant) {
    core.handle(line(REQUEST), now);
    let post = core.handle(mojang(500), now);
    core.handle(posted(&post, Some(message)), now);
}

#[test]
fn a_request_card_ends_as_joined_once_a_later_lookup_names_its_player() {
    let (mut core, now) = unnamed_card();
    let mut failed = core.handle(line(JOINED), now);
    failed.extend(core.handle(mojang(500), now));
    assert_eq!(edits(failed), [], "control: the lookup of the join failed");
    // The post of a chat line looks for the UUID of its author.
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let joined = Action::EditMessage {
        message: CARD,
        card: Card {
            footnote: None,
            spaced: false,
            color: Some(GREEN),
            head: Some(CardHead::Thumbnail(STEVE)),
            waits: None,
            sections: vec![
                "## ✅ Join request\n**Steve** joined the guild.".into(),
                format!("{NOT_LINKED}\n{NOT_BANNED}"),
            ],
            buttons: vec![],
        },
        enabled: false,
        pings: Vec::new(),
    };
    assert_eq!(edits(core.handle(mojang(200), now)), [joined]);
}

// The answer to an officer's command names Steve. Then his card shows his head.
fn names_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(officer_slash("unban", &["Steve"], "t1"), now);
    actions.extend(core.handle(mojang(200), now));
    actions
}

#[test]
fn a_request_card_keeps_its_text_and_expires_when_its_player_gets_a_name_but_does_not_join() {
    let (mut core, now) = unnamed_card();
    assert_eq!(edits(names_steve(&mut core, now)), []);
    let expiry = now + Duration::from_secs(300);
    let before = expiry - Duration::from_secs(1);
    assert_eq!(edits(core.handle(Event::Tick, before)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, expiry)),
        [offers_invite(CARD)]
    );
}

#[test]
fn a_ban_ends_the_invite_button_of_a_player_who_got_a_name_later() {
    let (mut core, now) = unnamed_card();
    names_steve(&mut core, now);
    let expiry = now + Duration::from_secs(300);
    core.handle(Event::Tick, expiry);
    let ban = admin_slash("ban", &["Steve", "griefing"], "t2");
    assert_eq!(edits(core.handle(ban, expiry)), [without_button(CARD)]);
}

#[test]
fn only_the_newest_card_of_a_player_who_got_a_name_later_offers_an_invite() {
    let second = MessageRef {
        message: NonZeroU64::new(71).unwrap(),
        ..CARD
    };
    let (mut core, now) = unnamed_card();
    let minute = Duration::from_secs(60);
    unnamed_request(&mut core, second, now + minute);
    names_steve(&mut core, now + minute);
    assert_eq!(
        edits(core.handle(Event::Tick, now + 5 * minute)),
        [without_button(CARD)]
    );
    assert_eq!(
        edits(core.handle(Event::Tick, now + 6 * minute)),
        [offers_invite(second)]
    );
}

#[test]
fn a_card_that_discord_names_late_shows_the_player_who_got_a_name_since_it_expired() {
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    core.handle(line(REQUEST), now);
    let post = core.handle(mojang(500), now);
    let expiry = now + Duration::from_secs(300);
    core.handle(Event::Tick, expiry);
    assert_eq!(edits(names_steve(&mut core, expiry)), []);
    assert_eq!(
        core.handle(posted(&post, Some(CARD)), expiry),
        [offers_invite(CARD)]
    );
}

#[test]
fn a_card_that_discord_refused_leaves_the_invite_button_to_the_older_card() {
    let (mut core, now) = unnamed_card();
    let minute = Duration::from_secs(60);
    core.handle(line(REQUEST), now + minute);
    let refused = core.handle(mojang(500), now + minute);
    core.handle(posted(&refused, None), now + minute);
    names_steve(&mut core, now + minute);
    assert_eq!(
        edits(core.handle(Event::Tick, now + 5 * minute)),
        [offers_invite(CARD)]
    );
}
