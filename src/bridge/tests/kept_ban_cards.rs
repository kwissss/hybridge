use super::ban_cards::{
    CARD, LEFT, LIFTED, ban_card_at, card_posted, edits, ended, posts, steve_banned,
};
use super::bans::{ban, steve_a_member};
use super::members_page::{feed, officer_opens};
use super::moderation::officer_slash;
use super::*;

fn left_to_officer() -> Ban {
    Ban {
        left_to_officer: true,
        ..ban("griefing", None)
    }
}

// The ban of `left_to_officer` is a second older than the one of `steve_banned`.
fn left_text() -> String {
    LEFT.replace("1700000003", "1700000002")
}

// The next member list after the first one, 2 minutes later.
fn next_list(core: &mut Core, rows: Vec<Event>, now: Instant) -> Vec<Action> {
    let later = now + Duration::from_secs(120);
    let opened = officer_opens(core, later);
    let sent = sends_over_time(core, opened, later);
    assert!(sent.contains(&Action::SendInGame("g members".into())));
    feed(core, rows, later + Duration::from_secs(6))
}

#[test]
fn a_restart_posts_one_ban_card_for_a_banned_player_who_is_still_in_the_guild() {
    let (mut core, now) = ready_core_with(Kept {
        bans: vec![left_to_officer()],
        ..ranked_kept()
    });
    assert_eq!(
        posts(feed(&mut core, steve_a_member(), now)),
        [ban_card_at(2)]
    );
    assert_eq!(posts(next_list(&mut core, steve_a_member(), now)), []);
}

#[test]
fn a_restart_posts_no_ban_card_for_a_banned_player_who_left_text() {
    let (mut core, now) = ready_core_with(Kept {
        bans: vec![left_to_officer()],
        ..ranked_kept()
    });
    let mut actions = Vec::new();
    for text in ONLINE_LIST {
        actions.extend(core.handle(line(text), now));
    }
    assert!(actions.contains(&Action::Save(Part::Bans(vec![ban("griefing", None)]))));
    assert_eq!(posts(actions), []);
}

// The bot gets the officer channel back only after the first member list.
#[test]
fn a_ban_card_waits_for_a_channel_that_the_bot_can_post_in() {
    let officer_channel = |on| {
        bot_access(BotAccess {
            channels: [(OFFICER_CHANNEL, on), (LOG_CHANNEL, false)].into(),
            ..BotAccess::default()
        })
    };
    let (mut core, now) = ready_core_with(Kept {
        bans: vec![left_to_officer()],
        ..ranked_kept()
    });
    core.handle(officer_channel(false), now);
    assert_eq!(posts(feed(&mut core, steve_a_member(), now)), []);
    assert_eq!(
        posts(core.handle(officer_channel(true), now)),
        [ban_card_at(2)]
    );
}

fn kept_card() -> BanCard {
    BanCard {
        uuid: STEVE,
        post: CARD,
    }
}

#[test]
fn the_store_keeps_a_ban_card_until_it_ends_or_is_deleted() {
    let (mut core, now) = steve_banned(ranked_kept());
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    assert_eq!(
        core.handle(posted(&actions, Some(CARD)), now),
        [Action::Save(Part::BanCards(vec![kept_card()]))]
    );
    let lifted = core.handle(officer_slash("unban", &["Steve"], "t2"), now);
    let forgotten = Action::Save(Part::BanCards(vec![]));
    assert!(lifted.contains(&forgotten), "{lifted:?}");
    let (mut core, now) = card_posted(ranked_kept());
    assert_eq!(
        core.handle(Event::MessagesDeleted(vec![CARD.message]), now),
        [forgotten]
    );
    let lifted = core.handle(officer_slash("unban", &["Steve"], "t2"), now);
    assert_eq!(edits(lifted), []);
}

#[test]
fn a_ban_card_from_before_a_restart_stays_the_only_one_and_ends() {
    let kept = |bans| Kept {
        bans,
        ban_cards: vec![kept_card()],
        ..ranked_kept()
    };
    let (mut core, now) = ready_core_with(kept(vec![left_to_officer()]));
    assert_eq!(posts(feed(&mut core, steve_a_member(), now)), []);
    let left = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(edits(left), [ended(&left_text())]);
    // Steve left while the bridge was off, so the first member list ends the card.
    let (mut core, now) = ready_core_with(kept(vec![left_to_officer()]));
    let mut actions = Vec::new();
    for text in ONLINE_LIST {
        actions.extend(core.handle(line(text), now));
    }
    assert_eq!(edits(actions), [ended(&left_text())]);
    // The ban ended while the bridge was off.
    let over = Ban {
        until: Some(wall(0) - Duration::from_secs(1)),
        ..left_to_officer()
    };
    let mut core = core_from(kept(vec![over]));
    let started = core.handle(Event::Tick, Instant::now());
    assert!(started.contains(&Action::Save(Part::BanCards(vec![]))));
    assert_eq!(edits(started), [ended(LIFTED)]);
}
