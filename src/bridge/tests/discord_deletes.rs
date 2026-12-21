use super::approvals::with_approval;
use super::auto_links::id;
use super::feature_permissions::page;
use super::join_requests::{JOINED, edits, request_posted, without_key};
use super::moderation::officer_slash;
use super::offers::{dm_ref, offer, saved_offers};
use super::waitlist::{
    EMPTY, SIGN_UP_CHANNEL, SIGN_UP_MESSAGE, open_waitlist, saved, sign_up, sign_up_access,
    sign_up_ref, state,
};
use super::*;

#[test]
fn a_deleted_guild_channel_relays_nothing_and_says_it_was_deleted() {
    let (mut core, now) = ranked_core_with((settings(), ranked_kept()));
    page(&mut core, "overview", now);
    let without_guild_channel = BotAccess {
        channels: [(OFFICER_CHANNEL, true), (LOG_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, without_guild_channel), now);
    assert_eq!(relay(&mut core, line("Guild > Steve [Member]: hi")), []);
    let overview = page(&mut core, "overview", now);
    assert!(
        overview.contains(
            "↳ ⚠️ **The guild channel is off** because the channel was deleted. Pick a new one."
        ),
        "{overview}"
    );
}

#[test]
fn a_deleted_sign_up_message_comes_back() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(SIGN_UP_MESSAGE)]), now);
    let again = MessageRef {
        channel: id(SIGN_UP_CHANNEL),
        message: id(61),
    };
    let next = posted(&deleted, Some(again));
    assert_eq!(
        untagged(deleted),
        [
            saved(&[], None),
            untagged_post(Post::Card {
                channel: id(SIGN_UP_CHANNEL),
                card: sign_up(EMPTY, "Nobody is waiting."),
            }),
        ]
    );
    assert_eq!(core.handle(next, now), [saved(&[], Some(again))]);
}

#[test]
fn a_deleted_message_that_the_bridge_does_not_keep_changes_nothing() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    assert_eq!(core.handle(Event::MessagesDeleted(vec![id(61)]), now), []);
}

#[test]
fn a_deleted_join_card_is_not_edited_when_the_player_joins() {
    let (mut core, now) = connected_core_with(without_key());
    request_posted(&mut core, now);
    assert_eq!(core.handle(Event::MessagesDeleted(vec![id(70)]), now), []);
    assert_eq!(edits(core.handle(line(JOINED), now)), []);
}

#[test]
fn a_deleted_approval_request_leaves_the_store() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let request = MessageRef {
        channel: OFFICER_CHANNEL,
        message: id(5000),
    };
    core.handle(posted(&asked, Some(request)), now);
    assert_eq!(
        core.handle(Event::MessagesDeleted(vec![id(5000)]), now),
        [Action::Save(Part::PendingApprovals(vec![]))]
    );
}

#[test]
fn a_deleted_offer_dm_is_not_edited_when_the_offer_ends() {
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
        core.handle(Event::MessagesDeleted(vec![dm_ref().message]), now),
        [saved_offers(
            &[],
            vec![offer(Duration::from_secs(3597), None)]
        )]
    );
    let ended = core.handle(Event::Tick, start + Duration::from_secs(3600));
    assert!(
        !ended
            .iter()
            .any(|action| matches!(action, Action::EditMessage { .. })),
        "{ended:?}"
    );
}
