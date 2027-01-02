use super::approvals::{SECOND_OFFICER, name_check, press_by, pressed};
use super::moderation::{KICKED, officer_slash, press, submit};
use super::*;

// The card of Steve, whom an officer banned this many seconds after the wall start.
pub(super) fn ban_card_at(at: u64) -> Action {
    let text = format!(
        "### Steve is banned but still in the guild\n**Reason** · griefing\n-# Banned by <@7> <t:{}:R>",
        1_700_000_000 + at
    );
    known(
        untagged_post(Post::Card {
            channel: OFFICER_CHANNEL,
            card: Card {
                buttons: vec![Button {
                    id: format!("ban-kick:{STEVE}"),
                    label: "Kick",
                    kind: ButtonKind::Red,
                    emoji: None,
                    disabled: false,
                }],
                ..untitled(&text, YELLOW)
            },
        }),
        STEVE,
    )
}

// For the ban of `steve_banned`.
pub(super) fn ban_card() -> Action {
    ban_card_at(3)
}

// Steve is a listed member, and the ban asked whether to kick him.
pub(super) fn steve_banned(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ranked_core_with(start);
    core.handle(officer_slash("ban", &["Steve", "griefing"], "t1"), now);
    (core, now)
}

pub(super) fn posts(actions: Vec<Action>) -> Vec<Action> {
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

pub(super) const CARD: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(5000).unwrap(),
};

pub(super) fn ended(text: &str) -> Action {
    known(
        Action::EditMessage {
            message: CARD,
            card: untitled(text, GREEN),
            enabled: false,
            pings: Vec::new(),
        },
        STEVE,
    )
}

pub(super) fn edits(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

// Nobody answered the question about Steve, and his card is in the officer channel.
pub(super) fn card_posted(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = steve_banned(start);
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    core.handle(posted(&actions, Some(CARD)), now);
    (core, now)
}

pub(super) const LEFT: &str = "### Steve is no longer in the guild\n**Reason for the ban** · griefing\n-# Banned by <@7> <t:1700000003:R>";
pub(super) const LIFTED: &str = "### The ban of Steve ended";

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

#[test]
fn a_refused_ban_card_does_not_come_again_for_a_later_ban() {
    let (mut core, now) = steve_banned(ranked_kept());
    let now = now + Duration::from_secs(60);
    let actions = core.handle(Event::Tick, now);
    core.handle(posted(&actions, None), now);
    core.handle(officer_slash("unban", &["Steve"], "t2"), now);
    let asked = core.handle(officer_slash("ban", &["Steve", "griefing"], "t3"), now);
    let question = asked.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } => card
            .buttons
            .iter()
            .find(|button| button.id.starts_with("cancel:")),
        _ => None,
    });
    let cancel = question.expect("a question about the kick").id.clone();
    core.handle(press(&cancel, "b1"), now);
    let later = core.handle(Event::Tick, now + Duration::from_secs(3600));
    assert_eq!(posts(later), []);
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
                if card.sections == ["Do you want to kick **Steve** from the guild?\n**Reason** · griefing"]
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
        answered.contains(&log_entry(
            "👢",
            "Member kicked",
            RED,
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
        (settings(), 99, "Only officers can use `/kick`."),
        (
            officers,
            UNRANKED,
            "You can't kick, mute, or ban members without a guild rank or a role with a rank ceiling.",
        ),
        (
            settings().with_kick_limit(Some(0)),
            OFFICER_ROLE,
            "You reached your daily limit of 0 kicks. Ask an admin to raise it.",
        ),
    ];
    for (settings, role, text) in cases {
        let (mut core, now) = card_posted((settings, ranked_kept()));
        let press = press_by(&format!("ban-kick:{STEVE}"), SECOND_OFFICER, role, "b9");
        let refusal = Response::PrivateCard(refused_card(text));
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
                if card_text(card).starts_with("### Kick Steve from the guild?\n**Reason** · griefing\n")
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
        [pressed(
            "b1",
            Response::PrivateCard(refused_card(
                "This card ended. If the player is still in the guild, use `/kick`."
            ))
        )]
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
