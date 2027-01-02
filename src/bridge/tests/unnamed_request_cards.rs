use super::escaped_officer_names::admin_slash;
use super::expired_requests::{offers_invite, without_button};
use super::join_requests::{CARD, JOINED, NOT_BANNED, NOT_LINKED, REQUEST, edits, without_key};
use super::moderation::officer_slash;
use super::*;

pub(super) fn mojang(status: u16) -> Event {
    let body = if status == 200 {
        super::player_links::MOJANG_STEVE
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
            undivided_buttons: false,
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

// Mojang does not name Steve at the join either, and then names him for his UUID, as the guild
// data asks.
#[test]
fn a_request_card_ends_as_joined_once_a_lookup_of_the_uuid_names_its_player() {
    let says_joined = |actions: Vec<Action>| {
        format!("{:?}", edits(actions)).contains("**Steve** joined the guild.")
    };
    let uuid_named = || {
        let fetch = Fetch::NameOfUuid(STEVE);
        fetched_with_limit(fetch, 200, super::player_links::MOJANG_STEVE, None)
    };
    for (label, named) in [("control: by name", mojang(200)), ("by UUID", uuid_named())] {
        let (mut core, now) = unnamed_card();
        core.handle(line(JOINED), now);
        core.handle(mojang(500), now);
        if label.starts_with("control") {
            core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
        }
        assert!(says_joined(core.handle(named, now)), "{label}");
    }
}

// The join waits for the same lookup of the name as the request, so the lookup of the UUID does
// not let the request go on.
#[test]
fn a_request_goes_on_only_with_the_lookup_of_its_name() {
    let steps = |auto_accept: bool, joins: bool| {
        let kept = Kept {
            links: vec![super::player_links::link(8, "Steve")],
            ..Kept::default()
        };
        let settings = settings().with_lookups(false).with_auto_accept(auto_accept);
        let (mut core, now) = settled_core_with((settings, kept));
        core.handle(line(REQUEST), now);
        if joins {
            core.handle(line(JOINED), now);
        }
        let uuid_named = fetched(Fetch::NameOfUuid(STEVE), super::player_links::MOJANG_STEVE);
        [uuid_named, mojang(200)].map(|answer| {
            let actions = core.handle(answer, now);
            let cards = (actions.iter())
                .filter(|action| format!("{action:?}").contains("wants to join the guild"))
                .count();
            (cards, super::auto_accept::accepts(&actions))
        })
    };
    let nothing = (0, false);
    assert_eq!(steps(false, false), [nothing, (1, false)]);
    assert_eq!(steps(true, false), [nothing, (0, true)]);
    assert_eq!(steps(false, true), [nothing, nothing], "joined");
    assert_eq!(steps(true, true), [nothing, nothing], "joined, auto-accept");
}

// The bridge knows Steve by his old name, so one answer names him and goes to the join too.
#[test]
fn a_request_of_a_renamed_player_who_joined_since_posts_no_card() {
    for (label, joins, card) in [("control: no join", false, true), ("joined", true, false)] {
        let kept = seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]);
        let (mut core, now) = settled_core_with((settings().with_lookups(false), kept));
        core.handle(line(REQUEST), now);
        if joins {
            core.handle(line(JOINED), now);
        }
        let named = format!("{:?}", core.handle(mojang(200), now));
        assert_eq!(named.contains("wants to join the guild"), card, "{label}");
    }
}

#[test]
fn a_request_keeps_the_players_name_when_only_the_lookup_of_the_uuid_answers() {
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    core.handle(line(REQUEST), now);
    let uuid_named = fetched(Fetch::NameOfUuid(STEVE), super::player_links::MOJANG_STEVE);
    core.handle(uuid_named, now);
    let card = format!("{:?}", core.handle(mojang(500), now));
    assert!(
        card.contains("**Steve** wants to join the guild.") && card.contains("join-accept:Steve"),
        "{card}"
    );
}

// Steve left while the bridge was away, so the member list still shows him.
#[test]
fn an_older_member_list_does_not_end_the_card_of_a_player_who_got_a_name_later() {
    for listed in [false, true] {
        let (settings, mut kept) = super::waitlist::open_waitlist();
        kept.player_names.clear();
        let (mut core, now) = settled_core_with((settings.with_lookups(false), kept));
        let at = now + Duration::from_secs(65);
        if listed {
            super::members_page::officer_opens(&mut core, at);
            super::offers::feed(&mut core, super::link_members::guild_list(&["Steve"]), at);
        }
        let requested = at + Duration::from_secs(5);
        unnamed_request(&mut core, CARD, requested);
        let named = edits(names_steve(&mut core, requested));
        let page = super::members_page::officer_opens(&mut core, requested);
        assert_eq!(
            format!("{page:?}").contains("Steve"),
            listed,
            "control: the Members page"
        );
        assert_eq!(named, [], "listed: {listed}");
    }
}

enum Step {
    Asks,
    Line(&'static str),
    List(&'static [&'static str]),
}

// Mojang is down during the steps, which are a minute apart, and then names Steve. Gives whether
// his card then says that he joined.
fn ends_as_joined(steps: &[Step], by_uuid: bool) -> bool {
    let (mut core, mut now) = settled_core_with(settings().with_lookups(false));
    for step in steps {
        now += Duration::from_secs(65);
        match step {
            Step::Asks => unnamed_request(&mut core, CARD, now),
            Step::Line(text) => {
                core.handle(line(text), now);
                core.handle(mojang(500), now);
            }
            Step::List(players) => {
                super::members_page::officer_opens(&mut core, now);
                super::offers::feed(&mut core, super::link_members::guild_list(players), now);
            }
        }
    }
    let named = match by_uuid {
        true => {
            let fetch = Fetch::NameOfUuid(STEVE);
            core.handle(fetched(fetch, super::player_links::MOJANG_STEVE), now)
        }
        false => names_steve(&mut core, now),
    };
    format!("{:?}", edits(named)).contains("**Steve** joined the guild.")
}

#[test]
fn only_a_join_or_a_list_from_after_the_request_ends_the_card_of_a_player_named_later() {
    use Step::{Asks, Line, List};
    let joins = || Line(JOINED);
    let steps = [
        ("joins", vec![Asks, joins()], true),
        ("joined before, and left unseen", vec![joins(), Asks], false),
        (
            "listed after a join before, and left unseen",
            vec![joins(), List(&["Steve"]), Asks],
            false,
        ),
        ("joins again", vec![joins(), Asks, joins()], true),
        (
            "joins and leaves",
            vec![Asks, joins(), Line("[VIP] Steve left the guild!")],
            false,
        ),
        (
            "joins and gets a rank",
            vec![
                Asks,
                joins(),
                Line("[VIP] Steve was promoted from Member to Officer"),
            ],
            true,
        ),
        (
            "joins, and a list shows him",
            vec![Asks, joins(), List(&["Steve"])],
            true,
        ),
        (
            "joins, and a list shows that he left",
            vec![Asks, joins(), List(&["Alex"])],
            false,
        ),
        ("a list shows him", vec![Asks, List(&["Steve"])], true),
    ];
    for by_uuid in [false, true] {
        let ends = (steps.iter()).map(|(label, steps, _)| (*label, ends_as_joined(steps, by_uuid)));
        let expected = steps.iter().map(|(label, _, ends)| (*label, *ends));
        assert_eq!(
            ends.collect::<Vec<_>>(),
            expected.collect::<Vec<_>>(),
            "by UUID: {by_uuid}"
        );
    }
}
