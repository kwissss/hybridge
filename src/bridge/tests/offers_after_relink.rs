use super::accounts::forcelink;
use super::join_requests::JOINED;
use super::offer_endings::offer_dm_closed_by_join;
use super::offers::{
    INVITED, audit, core_with_offer, core_with_offer_dm, dm_ref, ended, feed, info, saved_offers,
};
use super::player_links::{id, press};
use super::*;

fn second_dm_ref() -> MessageRef {
    MessageRef {
        channel: id(80),
        message: id(81),
    }
}

fn second_dm_closed_by_join() -> Action {
    let Action::EditMessage { card, enabled, .. } = offer_dm_closed_by_join() else {
        panic!("an edit of the DM");
    };
    Action::EditMessage {
        message: second_dm_ref(),
        card,
        enabled,
        pings: Vec::new(),
    }
}

// Member 8 holds an offer for Steve, whose link moves to member 9, the next in the queue. A second
// free slot gives 9 an offer for Steve too. The actions hold the DM of that offer.
fn core_with_two_offers() -> (Core, Instant, Vec<Action>) {
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    core.handle(line(INVITED), now + Duration::from_secs(4));
    let later = now + Duration::from_secs(5);
    core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Steve"), later);
    let left = core.handle(line("[VIP] Alex left the guild!"), later);
    assert!(left.contains(&guild_info_read()), "{left:?}");
    let read = later + Duration::from_secs(1);
    let second_dm = feed(&mut core, info("Members: 123/125"), read);
    // Hypixel answers the second invite, so the next line to the game waits for nothing.
    let invited = read + Duration::from_secs(1);
    core.handle(Event::Tick, invited);
    core.handle(line(INVITED), invited);
    (core, invited + Duration::from_secs(1), second_dm)
}

#[test]
fn a_join_ends_each_offer_of_the_player_and_closes_both_dms() {
    let (mut core, now, second_dm) = core_with_two_offers();
    core.handle(posted(&second_dm, Some(second_dm_ref())), now);
    let joined = core.handle(line(JOINED), now);
    let second_ended = audit(
        "The offer of <@9> (Steve) ended, because they joined the guild.",
        YELLOW,
    );
    for expected in [
        offer_dm_closed_by_join(),
        ended("they joined the guild"),
        second_dm_closed_by_join(),
        second_ended,
        saved_offers(&[], vec![]),
    ] {
        assert!(joined.contains(&expected), "{expected:?} in {joined:?}");
    }
}

#[test]
fn a_join_closes_the_second_offer_dm_once_its_id_comes() {
    let (mut core, now, second_dm) = core_with_two_offers();
    core.handle(line(JOINED), now);
    assert_eq!(
        core.handle(posted(&second_dm, Some(second_dm_ref())), now),
        [second_dm_closed_by_join()]
    );
}

// Steve took one of the two slots that the offers held.
#[test]
fn a_join_that_ends_two_offers_gives_the_other_slot_to_the_next_player() {
    let (mut core, now, _) = core_with_two_offers();
    core.handle(forcelink(3, &[ADMIN_ROLE], "10", "Alex"), now);
    let waits = core.handle(press("waitlist:join", 10), now);
    assert!(waits.contains(&guild_info_read()), "{waits:?}");
    let full = feed(&mut core, info("Members: 123/125"), now);
    assert!(
        !full
            .iter()
            .any(|action| matches!(action, Action::Post { .. })),
        "the offers hold both slots: {full:?}"
    );
    let later = now + Duration::from_secs(5);
    let joined = core.handle(line(JOINED), later);
    let sent = sends_over_time(&mut core, joined, later);
    assert!(sent.contains(&guild_info_read()), "{sent:?}");
    let read = later + Duration::from_secs(6);
    let offered = feed(&mut core, info("Members: 124/125"), read);
    let next = audit("Offered <@10> (Alex) a slot until <t:1700086421:f>.", GREEN);
    assert!(offered.contains(&next), "{offered:?}");
}

// The player takes the only slot that the offer held.
#[test]
fn a_join_that_ends_one_offer_reads_no_free_slots() {
    let (mut core, now) = core_with_offer();
    core.handle(line(INVITED), now + Duration::from_secs(4));
    let later = now + Duration::from_secs(5);
    let joined = core.handle(line(JOINED), later);
    assert!(
        joined.contains(&ended("they joined the guild")),
        "{joined:?}"
    );
    let sent = sends_over_time(&mut core, joined, later);
    assert!(!sent.contains(&guild_info_read()), "{sent:?}");
}
