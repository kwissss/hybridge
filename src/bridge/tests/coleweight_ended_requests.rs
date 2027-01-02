use super::auto_ranks::profile;
use super::coleweight::{GOOD, asked, at_place, coleweight};
use super::coleweight_joins::{
    GOOD_LINE, LINKED, accepts, least_5000, line_of_request, linked_steve, officers_decide, posts,
    seconds,
};
use super::join_requests::{CARD, JOINED, edits};
use super::lookups::profiles;
use super::player_links::MOJANG_STEVE;
use super::*;

#[test]
fn a_card_that_ends_leaves_out_what_never_came() {
    let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
    core.handle(line_of_request(), now);
    let post = core.handle(Event::Tick, now + seconds(3));
    core.handle(posted(&post, Some(CARD)), now + seconds(3));
    let joined = edits(core.handle(line(JOINED), now + seconds(4)));
    let [Action::EditMessage { card, .. }] = joined.as_slice() else {
        panic!("{joined:?}");
    };
    assert_eq!(
        card.sections,
        [format!("### [VIP] Steve joined the guild\n{LINKED}")]
    );
    let good = fetched(coleweight(STEVE), GOOD);
    assert_eq!(edits(core.handle(good, now + seconds(5))), []);
}

#[test]
fn the_card_of_an_expired_request_still_gets_a_late_answer() {
    let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
    core.handle(line_of_request(), now);
    let post = core.handle(Event::Tick, now + seconds(3));
    core.handle(posted(&post, Some(CARD)), now + seconds(3));
    core.handle(Event::Tick, now + seconds(303));
    let late = edits(core.handle(fetched(coleweight(STEVE), GOOD), now + seconds(304)));
    let [
        Action::EditMessage {
            card,
            enabled: true,
            ..
        },
    ] = late.as_slice()
    else {
        panic!("{late:?}");
    };
    assert_eq!(
        card.sections,
        [format!(
            "### The request from [VIP] Steve expired\n{GOOD_LINE}\n{LINKED}"
        )]
    );
    assert_eq!(card.buttons.len(), 2);
}

// The level takes more than the 3 seconds that the card waits.
#[test]
fn a_late_level_reaches_an_expired_card_but_not_a_joined_one() {
    let level = || fetched(profiles(STEVE), &profile(STEVE, 20_000));
    for joins in [true, false] {
        let (mut core, now) = connected_core_with(linked_steve(settings()));
        core.handle(line_of_request(), now);
        let post = core.handle(Event::Tick, now + seconds(3));
        core.handle(posted(&post, Some(CARD)), now + seconds(3));
        if joins {
            core.handle(line(JOINED), now + seconds(4));
        } else {
            core.handle(Event::Tick, now + seconds(303));
        }
        let late = edits(core.handle(level(), now + seconds(304)));
        let shown: Vec<_> = (late.iter())
            .map(|action| match action {
                Action::EditMessage { card, .. } => &card.sections[..],
                other => panic!("{other:?}"),
            })
            .collect();
        let expired = [
            "### The request from [VIP] Steve expired\n**SkyBlock level** · 200\n-# Linked to <@8> · Updated <t:1700000306:R>".to_string(),
        ];
        let expected: &[&[String]] = if joins { &[] } else { &[&expired] };
        assert_eq!(shown, expected, "joins: {joins}");
    }
}

// An officer accepted the player in the game before the card went out. Without the join, each case
// shows a card or accepts the player.
#[test]
fn a_player_who_joins_before_the_card_goes_out_gets_no_card_and_no_accept() {
    let weight = || fetched(coleweight(STEVE), GOOD);
    let level = || fetched(profiles(STEVE), &profile(STEVE, 20_000));
    let place_100 = || fetched(coleweight(STEVE), &at_place(100));
    let least_level = || settings().with_auto_accept(true).with_min_level(200);
    for joins in [true, false] {
        for (label, settings, at, late) in [
            ("the Coleweight", officers_decide(), 2, weight()),
            (
                "the Coleweight after the limit",
                officers_decide(),
                4,
                weight(),
            ),
            ("the level", settings(), 2, level()),
            ("the level after the limit", settings(), 4, level()),
            ("the place of auto-accept", least_5000(), 2, place_100()),
            ("the level of auto-accept", least_level(), 2, level()),
        ] {
            let (mut core, now) = connected_core_with(linked_steve(settings));
            core.handle(account_login("TIDEWATERRRRRRRR"), now);
            core.handle(line_of_request(), now);
            if joins {
                core.handle(line(JOINED), now + seconds(1));
            }
            let mut after = core.handle(Event::Tick, now + seconds(at - 1));
            after.extend(core.handle(late, now + seconds(at)));
            for second in [5, 6, 306] {
                after.extend(core.handle(Event::Tick, now + seconds(second)));
            }
            let shows = accepts(&after) || !posts(after).is_empty();
            assert_eq!(shows, !joins, "{label}, joins: {joins}");
        }
    }
}

// The name of the player comes from Mojang after the join.
#[test]
fn a_player_who_joins_before_their_name_is_known_gets_no_card() {
    let (settings, kept) = linked_steve(officers_decide());
    let kept = Kept {
        player_names: vec![],
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(line_of_request(), now);
    core.handle(line(JOINED), now + seconds(1));
    let mojang = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    let mut after = core.handle(mojang, now + seconds(2));
    after.extend(core.handle(Event::Tick, now + seconds(3)));
    let requests = |action: &Action| format!("{action:?}").contains("wants to join the guild");
    assert!(!after.iter().any(requests), "{after:?}");
    assert_eq!(asked(&after), []);
}

// The kept join date is older than the request, so it does not count as a join.
#[test]
fn a_former_member_who_asks_again_gets_a_card() {
    let (mut core, now) = connected_core_with(linked_steve(officers_decide()));
    core.handle(line(JOINED), now);
    core.handle(line("[VIP] Steve left the guild!"), now + seconds(60));
    core.handle(line_of_request(), now + seconds(120));
    let answered = core.handle(fetched(coleweight(STEVE), GOOD), now + seconds(121));
    let cards = posts(answered);
    let wants = |action: &Action| format!("{action:?}").contains("wants to join the guild");
    assert!(matches!(&cards[..], [card] if wants(card)), "{cards:?}");
}
