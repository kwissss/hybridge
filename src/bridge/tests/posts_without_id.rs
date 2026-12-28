// Discord took the post, but its answer cannot be read, so the bridge does not know the message.
use super::approvals::{SECOND_OFFICER, press_by, with_approval};
use super::auto_link_notices::notice_dm_and_message;
use super::auto_links::{core_with_auto_link, id, link, press};
use super::ban_cards::steve_banned;
use super::blank_marks::{blank_core, says};
use super::competition_world::{World, november};
use super::grouped_notices::{alex_joins, alex_leaves, grouped_core};
use super::head_emojis::uploaded;
use super::join_requests::{JOINED, REQUEST, without_key};
use super::moderation::officer_slash;
use super::offers::{OFFER_END, audit, core_with_offer_dm};
use super::rank_grace_notices::{BOTH, CARLS, STEVES, dms, linked, notices};
use super::waitlist::{
    EMPTY, SIGN_UP_CHANNEL, SIGN_UP_MESSAGE, open_waitlist, sign_up, sign_up_access,
};
use super::*;

const MINUTE: Duration = Duration::from_secs(60);

fn without_id(actions: &[Action]) -> Event {
    Event::PostedWithoutId(tag_of(actions))
}

fn edits(actions: &[Action]) -> usize {
    let edits = |action: &&Action| matches!(action, Action::EditMessage { .. });
    actions.iter().filter(edits).count()
}

#[test]
fn a_sign_up_message_without_an_id_alerts_that_it_cannot_change_and_a_restart_posts_a_new_one() {
    let (mut core, now) = ready_core_with(open_waitlist());
    core.handle(sign_up_access(true), now);
    let deleted = core.handle(Event::MessagesDeleted(vec![id(SIGN_UP_MESSAGE)]), now);
    let kept = deleted.iter().find_map(|action| match action {
        Action::Save(Part::Waitlist(state)) => Some(state.clone()),
        _ => None,
    });
    assert_eq!(
        core.handle(without_id(&deleted), now),
        [alert(
            AlertKind::SignUpWithoutId,
            "The waitlist sign-up message in <#50> is up, but Hybridge can't update it. You can delete it, because a new one comes at the next restart.",
            YELLOW
        )]
    );
    let joined = core.handle(press("waitlist:join", 8), now);
    assert_eq!(edits(&joined), 0, "{joined:?}");

    let (settings, before) = open_waitlist();
    let mut core = core_from((
        settings,
        Kept {
            waitlist: kept.expect("a save"),
            ..before
        },
    ));
    let mut started = core.handle(Event::Tick, now);
    started.extend(core.handle(sign_up_access(true), now));
    let new = untagged_post(Post::Card {
        channel: id(SIGN_UP_CHANNEL),
        card: sign_up(EMPTY, "Nobody is waiting."),
    });
    let started = untagged(started);
    assert!(started.contains(&new), "{started:?}");
}

#[test]
fn a_waitlist_that_closed_before_the_answer_without_an_id_alerts_nobody() {
    let mut core = core_from(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    let now = Instant::now();
    core.handle(Event::Tick, now);
    let post = core.handle(sign_up_access(true), now);
    let open = super::panel::member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let close = super::panel::panel_press("set:joining.waitlist_channel", &[], "b1");
    core.handle(close, now);
    assert_eq!(core.handle(without_id(&post), now), []);
}

#[test]
fn an_offer_whose_dm_has_no_id_stays_open_without_an_alert() {
    let (mut core, now, dm) = core_with_offer_dm();
    let later = now + Duration::from_secs(5);
    assert_eq!(core.handle(without_id(&dm), later), []);
    let ticked = core.handle(Event::Tick, later + MINUTE);
    assert!(dms(&ticked).is_empty(), "{ticked:?}");
    // The offer lasts its day, and its end changes no DM.
    let ended = core.handle(Event::Tick, now + Duration::from_secs(86_400));
    let expired = audit(
        "The offer of <@8> (Steve) ended, because 24 hours passed.",
        YELLOW,
    );
    assert!(ended.contains(&expired), "after {OFFER_END}: {ended:?}");
    assert_eq!(edits(&ended), 0, "{ended:?}");
}

#[test]
fn a_member_whose_demotion_dm_has_no_id_does_not_count_as_one_without_a_dm() {
    let mut guild = linked(&[(STEVES, "Steve"), (CARLS, "Carl")]);
    let ran = guild.run(0, &BOTH);
    let mut answered = Vec::new();
    for (tag, _, _) in dms(&ran) {
        answered.extend(guild.core.handle(Event::PostedWithoutId(tag), guild.now));
    }
    answered.extend(guild.core.handle(Event::Tick, guild.now));
    assert_eq!(
        notices(&answered),
        ["**Automatic ranks**\n\
          These members have a week to meet the coleweight place of their rank again:\n\
          Carl (Elite), Steve (Officer, SkyBlock API hidden)"]
    );
}

#[test]
fn a_link_notice_whose_reply_has_no_id_does_not_go_out_again() {
    let (mut core, now) = core_with_auto_link();
    let first = core.handle(discord("Alice", "hi"), now);
    assert!(notice_dm_and_message(&first).is_some(), "{first:?}");
    let replied = Event::DirectMessageFailed {
        link: link(9, "PolarBlunk"),
        refused: true,
        reply: PostOutcome::WithoutId,
    };
    assert_eq!(core.handle(replied, now), []);
    let again = core.handle(discord("Alice", "hi again"), now);
    assert_eq!(notice_dm_and_message(&again), None);
    // The bridge deletes a reply that it knows after 5 minutes.
    let later = core.handle(Event::Tick, now + 5 * MINUTE);
    let deletes = |action: &Action| matches!(action, Action::DeleteMessage { .. });
    assert!(!later.iter().any(deletes), "{later:?}");
}

#[test]
fn a_competition_card_without_an_id_goes_out_once() {
    let mut world = World::new("competition-without-id");
    world.posts_named = false;
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(60);
    assert_eq!(world.posts.len(), 1);
    world.forget();
    world.start_again();
    world.wait(60);
    world.handle(bot_access(BotAccess::default()));
    world.in_game("Bob", "!comp join");
    world.wait(60);
    assert_eq!((&world.posts[..], &world.edits[..]), (&[][..], &[][..]));
    // The start and the end each post a card of their own, once.
    for day in [16, 19] {
        world.forget();
        world.go_to(november(day, 1, 0));
        world.start_again();
        world.wait(60);
        assert_eq!(world.posts.len(), 1, "{day}: {:?}", world.posts);
        assert_eq!(world.edits, [], "{day}");
    }
}

#[test]
fn a_started_card_without_an_id_closes_the_card_before_it() {
    let mut world = World::new("competition-start-without-id");
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(60);
    world.forget();
    world.posts_named = false;
    world.go_to(november(16, 1, 0));
    world.start_again();
    world.go_to(november(17, 1, 0));
    let [(101, old, false)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(
        old.sections,
        ["## 🏆 Winter Rush\nThis competition has started. Its new card is below."]
    );
    assert_eq!(world.posts.len(), 1, "{:?}", world.posts);
}

#[test]
fn a_chat_line_as_the_player_without_an_id_goes_out_once() {
    let (mut core, now) = ready_core_with((
        settings().with_chat_look(ChatLook::AsPlayer),
        seen_members(&[(STEVE, "Steve", 1_600_000_000)]),
    ));
    let line = core.handle(says("Steve", "hi"), now);
    assert_eq!(core.handle(without_id(&line), now), []);
    let ticked = core.handle(Event::Tick, now + MINUTE);
    let posts = |action: &Action| matches!(action, Action::PostChat(_) | Action::Post { .. });
    assert!(!ticked.iter().any(posts), "{ticked:?}");
}

// The features that forget a message without an ID, as one that Discord refused. In the control,
// the event after the post changes the message.
#[test]
fn a_card_without_an_id_stays_as_it_was_posted() {
    type Case = (
        &'static str,
        fn() -> (Core, Instant, Vec<Action>),
        fn() -> Event,
    );
    let cases: [Case; 5] = [
        (
            "join card",
            || {
                let (mut core, now) = connected_core_with(without_key());
                let post = core.handle(line(REQUEST), now);
                (core, now, post)
            },
            || line(JOINED),
        ),
        (
            "ban card",
            || {
                let (mut core, now) = steve_banned(ranked_kept());
                let now = now + MINUTE;
                let post = core.handle(Event::Tick, now);
                (core, now, post)
            },
            || line("[VIP] Steve left the guild!"),
        ),
        (
            "grouped notices",
            || {
                let (mut core, now) = grouped_core();
                let post = core.handle(alex_joins(), now);
                (core, now, post)
            },
            alex_leaves,
        ),
        (
            "head of a card",
            || {
                let (mut core, now) = blank_core();
                let post = core.handle(says("Steve", "hi"), now);
                (core, now, post)
            },
            || uploaded(STEVE, Some(5001)),
        ),
        (
            "approval request",
            || {
                let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
                read_ranks(&mut core, now);
                let post = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
                (core, now, post)
            },
            || press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        ),
    ];
    let changes = |actions: &[Action]| {
        let kept = |action: &&Action| matches!(action, Action::Save(Part::PendingApprovals(_)));
        edits(actions) + actions.iter().filter(kept).count()
    };
    let shown = |actions: Vec<Action>| -> Vec<Action> {
        let post = |action: &Action| matches!(action, Action::Post { .. });
        untagged(actions).into_iter().filter(post).collect()
    };
    for (name, start, event) in cases {
        let named = MessageRef {
            channel: GUILD_CHANNEL,
            message: id(5000),
        };
        let (mut core, now, post) = start();
        core.handle(posted(&post, Some(named)), now);
        assert_ne!(changes(&core.handle(event(), now)), 0, "control: {name}");

        let (mut core, now, post) = start();
        assert_eq!(core.handle(without_id(&post), now), [], "{name}");
        let mut after = core.handle(event(), now);
        after.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        assert_eq!(changes(&after), 0, "{name}: {after:?}");
        let [first] = &shown(post)[..] else {
            panic!("{name}: one post");
        };
        assert!(!shown(after).contains(first), "{name}: a second post");
    }
}
