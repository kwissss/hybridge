use super::approvals::{SECOND_OFFICER, name_check, press_by, pressed};
use super::bans::{ban, steve_a_member};
use super::members_page::{feed, officer_opens};
use super::moderation::{KICKED, officer_slash, press, submit, updated};
use super::*;

fn ban_card() -> Action {
    known(
        untagged_post(Post::Card {
            channel: OFFICER_CHANNEL,
            card: Card {
                buttons: vec![Button {
                    id: format!("ban-kick:{STEVE}"),
                    label: "Kick",
                    danger: true,
                    emoji: None,
                    disabled: false,
                }],
                ..answer(
                    "Banned player",
                    "**Steve** is banned but still in the guild.\nBanned by <@7>. Reason: griefing",
                    YELLOW,
                )
            },
        }),
        STEVE,
    )
}

// Steve is a listed member, and the ban asked whether to kick him.
pub(super) fn steve_banned(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ranked_core_with(start);
    core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
    (core, now)
}

fn posts(actions: Vec<Action>) -> Vec<Action> {
    untagged(actions)
        .into_iter()
        .filter(|action| matches!(action, Action::Post { .. }))
        .collect()
}

#[test]
fn a_kick_question_of_a_ban_that_nobody_answers_posts_one_ban_card() {
    let expired = Duration::from_secs(60);
    let ways: [(&str, Vec<Event>, Event); 3] = [
        ("tick", vec![], Event::Tick),
        ("late confirm", vec![], press("confirm:600", "b1")),
        (
            "late name check",
            vec![press("confirm:600", "b1")],
            submit("Steve"),
        ),
    ];
    for (label, before, end) in ways {
        let (mut core, now) = steve_banned(ranked_kept());
        for event in before {
            core.handle(event, now);
        }
        let early = core.handle(Event::Tick, now + expired - Duration::from_secs(1));
        assert_eq!(posts(early), [], "{label}");
        assert_eq!(
            posts(core.handle(end, now + expired)),
            [ban_card()],
            "{label}"
        );
        let later = core.handle(Event::Tick, now + expired + Duration::from_secs(1));
        assert_eq!(posts(later), [], "{label}");
    }
}

const CARD: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(5000).unwrap(),
};

fn ended(text: &str) -> Action {
    known(
        Action::EditMessage {
            message: CARD,
            card: answer("Banned player", text, GREEN),
            enabled: false,
            pings: Vec::new(),
        },
        STEVE,
    )
}

fn edits(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

// Nobody answered the question about Steve, and his card is in the officer channel.
fn card_posted(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = steve_banned(start);
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    core.handle(posted(&actions, Some(CARD)), now);
    (core, now)
}

const LEFT: &str = "**Steve** is no longer in the guild.";
const LIFTED: &str = "The ban of **Steve** ended.";

#[test]
fn a_ban_card_ends_once_the_player_leaves_or_the_ban_ends() {
    let cases = [
        ("leave", line("[VIP] Steve left the guild!"), LEFT),
        (
            "kick",
            line("[VIP] Steve was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!"),
            LEFT,
        ),
        ("unban", officer_slash("unban", &["Steve"], "t2"), LIFTED),
    ];
    for (label, end, text) in cases {
        let (mut core, now) = card_posted(ranked_kept());
        assert_eq!(edits(core.handle(end, now)), [ended(text)], "{label}");
        let later = core.handle(Event::Tick, now + Duration::from_secs(1));
        assert_eq!(edits(later), [], "{label}");
    }
}

#[test]
fn a_ban_card_that_ends_before_discord_names_its_message_ends_then() {
    let (mut core, now) = steve_banned(ranked_kept());
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    core.handle(officer_slash("unban", &["Steve"], "t2"), now);
    assert_eq!(
        core.handle(posted(&actions, Some(CARD)), now),
        [ended(LIFTED)]
    );
}

#[test]
fn a_ban_card_that_discord_refused_comes_again_after_the_next_unanswered_kick() {
    let (mut core, now) = steve_banned(ranked_kept());
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    assert_eq!(core.handle(posted(&actions, None), now), []);
    core.handle(officer_slash("kick", &["Steve", "griefing"], "t2"), now);
    let expired = core.handle(Event::Tick, now + Duration::from_secs(60));
    assert_eq!(posts(expired), [ban_card()]);
}

fn pressed_kick(token: &str) -> Event {
    press(&format!("ban-kick:{STEVE}"), token)
}

#[test]
fn the_kick_button_of_a_ban_card_asks_as_slash_kick_does_and_the_kick_ends_the_card() {
    let (mut core, now) = card_posted(ranked_kept());
    let asked = core.handle(pressed_kick("b1"), now);
    assert!(
        matches!(
            &asked[..],
            [Action::Respond { response: Response::PrivateCard(card), .. }]
                if card.sections == ["**Kick**\nKick Steve? Reason: griefing"]
        ),
        "{asked:?}"
    );
    core.handle(press("confirm:700", "b2"), now);
    let kicking = core.handle(name_check(700, 800, "m1", "Steve"), now);
    assert_eq!(
        sends(kicking),
        [Action::SendInGame(format!("g kick {STEVE} griefing"))]
    );
    let answered = core.handle(line(KICKED), now);
    assert!(
        answered.contains(&entry_at(
            "Member kicked",
            KICKED,
            GREEN,
            Some(STEVE),
            &[("Player", "Steve"), ("By", "<@7>"), ("Reason", "griefing")],
            63
        )),
        "{answered:?}"
    );
    assert_eq!(edits(answered), [ended(LEFT)]);
}

#[test]
fn the_kick_button_of_a_ban_card_is_refused_as_slash_kick_is() {
    const UNRANKED: u64 = 23;
    let roles = [OFFICER_ROLE, UNRANKED].map(|role| NonZeroU64::new(role).unwrap());
    let officers = settings().with_officer_roles(roles.to_vec());
    let cases = [
        (
            settings(),
            99,
            "Not allowed",
            "Only officers can use /kick.",
        ),
        (
            officers,
            UNRANKED,
            "Kick",
            "You can't kick, mute, or ban members without a guild rank or a role with a rank ceiling.",
        ),
        (
            settings().with_kick_limit(Some(0)),
            OFFICER_ROLE,
            "Kick",
            "You reached your daily limit of 0 kicks. Ask an admin to raise it.",
        ),
    ];
    for (settings, role, title, text) in cases {
        let (mut core, now) = card_posted((settings, ranked_kept()));
        let press = press_by(&format!("ban-kick:{STEVE}"), SECOND_OFFICER, role, "b9");
        let refusal = Response::PrivateCard(answer(title, text, RED));
        assert_eq!(core.handle(press, now)[0], pressed("b9", refusal), "{text}");
    }
}

#[test]
fn the_kick_from_a_ban_card_waits_for_approval() {
    let (mut core, now) = card_posted((settings().with_kick_approval(true), ranked_kept()));
    core.handle(pressed_kick("b1"), now);
    core.handle(press("confirm:700", "b2"), now);
    let waiting = posts(core.handle(name_check(700, 800, "m1", "Steve"), now));
    assert!(
        matches!(
            &waiting[..],
            [Action::Post { post: Post::Card { card, .. }, .. }]
                if card_text(card).starts_with("<@7> asks for /kick Steve griefing.")
        ),
        "{waiting:?}"
    );
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

// The kick that the ban asked about waits for a second officer.
fn kick_waits_for_approval() -> (Core, Instant) {
    let (mut core, now) = steve_banned((settings().with_kick_approval(true), ranked_kept()));
    core.handle(press("confirm:600", "b1"), now);
    core.handle(name_check(600, 800, "m1", "Steve"), now);
    (core, now)
}

#[test]
fn a_kick_of_a_banned_player_that_nobody_approves_posts_one_ban_card() {
    let (mut core, now) = kick_waits_for_approval();
    let early = core.handle(Event::Tick, now + DAY - Duration::from_secs(1));
    assert_eq!(posts(early), []);
    assert_eq!(posts(core.handle(Event::Tick, now + DAY)), [ban_card()]);
    let later = core.handle(Event::Tick, now + DAY + Duration::from_secs(1));
    assert_eq!(posts(later), []);
}

// The officer cancelled the kick, so only a kick may bring the card back.
#[test]
fn a_demotion_of_a_banned_player_that_nobody_approves_posts_no_ban_card() {
    let (mut core, now) = steve_banned((settings().with_demote_approval(true), ranked_kept()));
    core.handle(press("cancel:600", "b1"), now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t2"), now);
    assert_eq!(posts(asked).len(), 1);
    let ended = core.handle(Event::Tick, now + DAY);
    assert!(
        ended
            .iter()
            .any(|action| matches!(action, Action::DirectMessage { .. })),
        "{ended:?}"
    );
    assert_eq!(posts(ended), []);
}

#[test]
fn a_denied_kick_of_a_banned_player_posts_no_ban_card() {
    let (mut core, now) = kick_waits_for_approval();
    let deny = press_by("deny:800", SECOND_OFFICER, OFFICER_ROLE, "b2");
    let mut actions = core.handle(deny, now);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::DirectMessage { .. })),
        "{actions:?}"
    );
    actions.extend(core.handle(Event::Tick, now + DAY));
    assert_eq!(posts(actions), []);
}

#[test]
fn a_kick_confirmed_while_the_bridge_is_offline_posts_one_ban_card() {
    let (mut core, now) = steve_banned(ranked_kept());
    core.handle(press("confirm:600", "b1"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let mut actions = core.handle(submit("Steve"), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let cards = posts(actions);
    assert_eq!(
        cards.iter().filter(|post| **post == ban_card()).count(),
        1,
        "{cards:?}"
    );
    let later = core.handle(Event::Tick, now + Duration::from_secs(2));
    assert!(!posts(later).contains(&ban_card()));
}

// The officer confirmed the kick, and its line went out.
#[test]
fn a_confirmed_kick_that_does_not_go_through_posts_one_ban_card() {
    let ways: [(&str, Duration, Event); 3] = [
        ("no answer", Duration::from_secs(60), Event::Tick),
        (
            "lost connection",
            Duration::from_secs(1),
            Event::Disconnected(Side::Minecraft),
        ),
        (
            "refused by Hypixel",
            Duration::from_secs(1),
            line("You do not have permission to use this command!"),
        ),
    ];
    for (label, wait, end) in ways {
        let (mut core, now) = steve_banned(ranked_kept());
        core.handle(press("confirm:600", "b1"), now);
        let mut sent = core.handle(submit("Steve"), now);
        sent.extend(core.handle(Event::Tick, now));
        assert!(
            sent.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))),
            "{label}"
        );
        assert_eq!(posts(sent), [], "{label}");
        let mut actions = core.handle(end, now + wait);
        for second in 1..=60 {
            actions.extend(core.handle(Event::Tick, now + wait + Duration::from_secs(second)));
        }
        let cards = posts(actions);
        let cards = cards.iter().filter(|post| **post == ban_card());
        assert_eq!(cards.count(), 1, "{label}");
    }
}

#[test]
fn a_confirmed_kick_that_never_goes_out_posts_one_ban_card() {
    let (mut core, now) = steve_banned(ranked_kept());
    core.handle(press("confirm:600", "b1"), now);
    // The mute takes the next turn of the send queue, so the kick still waits.
    core.handle(officer_slash("mute", &["Steve", "1h"], "t2"), now);
    let mut actions = core.handle(submit("Steve"), now);
    actions.extend(core.handle(Event::Disconnected(Side::Minecraft), now));
    for second in 1..=120 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    assert!(!actions.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))));
    let cards = posts(actions);
    let cards = cards.iter().filter(|post| **post == ban_card());
    assert_eq!(cards.count(), 1);
}

#[test]
fn a_kick_that_hypixel_refuses_twice_for_speed_posts_one_ban_card() {
    let (mut core, now) = steve_banned(ranked_kept());
    let at = |second| now + Duration::from_secs(second);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    let mut once = core.handle(line(TOO_FAST), at(1));
    once.extend(core.handle(Event::Tick, at(2)));
    assert!(once.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))));
    assert_eq!(posts(once), []);
    let twice = posts(core.handle(line(TOO_FAST), at(3)));
    assert!(twice.contains(&ban_card()), "{twice:?}");
}

#[test]
fn a_failed_kick_from_a_ban_card_posts_no_second_ban_card() {
    let (mut core, now) = card_posted(ranked_kept());
    core.handle(pressed_kick("b1"), now);
    core.handle(press("confirm:700", "b2"), now);
    let mut actions = core.handle(name_check(700, 800, "m1", "Steve"), now);
    actions.extend(core.handle(Event::Tick, now));
    assert!(actions.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(60)));
    assert!(!posts(actions).contains(&ban_card()));
}

#[test]
fn an_unanswered_question_from_the_kick_button_posts_no_second_ban_card() {
    let (mut core, now) = card_posted(ranked_kept());
    core.handle(pressed_kick("b1"), now);
    let expired = core.handle(Event::Tick, now + Duration::from_secs(60));
    assert_eq!(posts(expired), []);
}

// Discord refused the edit that ended the card, so its button is still there.
#[test]
fn a_press_on_a_ban_card_that_ended_kicks_nobody() {
    let (mut core, now) = card_posted(ranked_kept());
    core.handle(officer_slash("unban", &["Steve"], "t2"), now);
    assert_eq!(
        core.handle(pressed_kick("b1"), now),
        [updated(answer(
            "Banned player",
            "This card ended. If the player is still in the guild, use /kick.",
            RED
        ))]
    );
}

#[test]
fn a_ban_whose_kick_is_confirmed_or_cancelled_posts_no_ban_card() {
    let (mut core, now) = steve_banned(ranked_kept());
    core.handle(press("confirm:600", "b1"), now);
    let mut actions = core.handle(submit("Steve"), now);
    actions.extend(core.handle(line(KICKED), now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(60)));
    assert!(actions.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))));
    assert_eq!(posts(actions), []);
    let (mut core, now) = steve_banned(ranked_kept());
    let mut actions = core.handle(press("cancel:600", "b1"), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(60)));
    assert_eq!(posts(actions), []);
}

fn left_to_officer() -> Ban {
    Ban {
        left_to_officer: true,
        ..ban("griefing", None)
    }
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
    assert_eq!(posts(feed(&mut core, steve_a_member(), now)), [ban_card()]);
    assert_eq!(posts(next_list(&mut core, steve_a_member(), now)), []);
}

#[test]
fn a_restart_posts_no_ban_card_for_a_banned_player_who_left() {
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
    assert_eq!(posts(core.handle(officer_channel(true), now)), [ban_card()]);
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
    assert_eq!(edits(left), [ended(LEFT)]);
    // Steve left while the bridge was off, so the first member list ends the card.
    let (mut core, now) = ready_core_with(kept(vec![left_to_officer()]));
    let mut actions = Vec::new();
    for text in ONLINE_LIST {
        actions.extend(core.handle(line(text), now));
    }
    assert_eq!(edits(actions), [ended(LEFT)]);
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
