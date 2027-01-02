use super::auto_accept::accept_audit;
use super::bans::{ban, banned_kick_audit, steve};
use super::boop::{BOOPED, slash_boop};
use super::join_requests::{JOINED, polarblunk_request};
use super::kicks::{confirmed_kick, steve_kick};
use super::members_page::{feed, four_members, officer_opens};
use super::moderation::{KICKED, modal_interaction, result};
use super::panel::{panel_of, panel_press, text};
use super::player_links::{MOJANG_POLARBLUNK, link};
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::purge_kicks::{ALEX_KICKED, kick_audit};
use super::*;

const POLARBLUNK_JOINED: &str = "[MVP+] PolarBlunk joined the guild!";

// A purge kick of Alex, the kick of Steve, who is banned and joined, and the auto-accept of
// PolarBlunk go out one after another.
fn three_in_flight() -> (Core, Instant) {
    let (mut core, now) = listed_without_key(
        (
            stay(Some(30), None).with_auto_accept(true),
            Kept {
                bans: vec![ban("griefing", None)],
                links: vec![link(9, "PolarBlunk")],
                ..seen_members(&[(ALEX, "Alex", LONG_AGO)])
            },
        ),
        four_members(),
    );
    core.handle(panel_press("purge:review", &[], "b1"), now);
    let mut actions = core.handle(panel_press("purge:kick_count", &["1"], "b2"), now);
    core.handle(line(JOINED), now);
    actions.extend(core.handle(steve(), now));
    core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    actions.extend(core.handle(mojang, now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            Action::SendInGame(format!("g kick {ALEX} Did not meet the stay conditions")),
            Action::SendInGame(format!("g kick {STEVE} griefing")),
            Action::SendInGame(format!("g accept {POLARBLUNK}")),
        ]
    );
    (core, now + Duration::from_secs(5))
}

#[test]
fn each_answer_goes_to_its_command_in_the_order_they_went_out() {
    let unknown = "Can't find a player by the name of 'NoSuchPlayer123'";
    // A rejection names no command, so it answers the oldest one.
    let cases = [
        ("the kick", ALEX_KICKED, GREEN),
        ("captured: unknown player", unknown, RED),
    ];
    for (label, first, color) in cases {
        let (mut core, now) = three_in_flight();
        let accepted = accept_audit(
            "PolarBlunk",
            "Linked to <@9>, and not banned.",
            POLARBLUNK_JOINED,
            GREEN,
            15,
        );
        let answers = [
            (first, kick_audit("Alex", first, color, 15)),
            (KICKED, banned_kick_audit(KICKED, GREEN, 15)),
            (POLARBLUNK_JOINED, accepted),
        ];
        for (answer, audit) in answers {
            let actions = core.handle(line(answer), now);
            assert!(actions.contains(&audit), "{label}, {answer}: {actions:?}");
        }
    }
}

#[test]
fn each_command_without_an_answer_hears_so_once_its_ten_seconds_end() {
    let (mut core, now) = three_in_flight();
    let no_answer = "Hypixel did not answer.";
    let actions = core.handle(Event::Tick, now + Duration::from_secs(10));
    for audit in [
        kick_audit("Alex", no_answer, YELLOW, 25),
        banned_kick_audit(no_answer, YELLOW, 25),
        accept_audit(
            "PolarBlunk",
            "Linked to <@9>, and not banned.",
            no_answer,
            YELLOW,
            25,
        ),
    ] {
        assert!(actions.contains(&audit), "{audit:?}: {actions:?}");
    }
}

#[test]
fn the_end_of_a_guild_read_names_the_event_that_sent_its_line() {
    let (mut core, now) = ready_core();
    // The member list went out half a second before the core was ready.
    let sent = now - Duration::from_millis(500);
    let ended: Vec<Instant> = ONLINE_LIST
        .iter()
        .flat_map(|text| core.handle_traced(line(text), now).1.ended)
        .collect();
    assert_eq!(ended, [sent]);
    let (mut core, now) = ready_core();
    let (_, late) = core.handle_traced(Event::Tick, now + Duration::from_millis(9500));
    assert_eq!(late.ended, [now - Duration::from_millis(500)]);
}

#[test]
fn the_end_of_a_member_command_names_the_event_that_sent_its_line() {
    for (label, answer) in [
        ("answered", BOOPED),
        ("failed", "That player is not online!"),
    ] {
        let (mut core, now) = settled_core();
        core.handle(slash_boop("alex"), now);
        let (_, note) = core.handle_traced(line(answer), now + Duration::from_secs(1));
        assert_eq!(note.ended, [now], "{label}");
    }
    let (mut core, now) = settled_core();
    core.handle(slash_boop("alex"), now);
    let (_, note) = core.handle_traced(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(note.ended, [now], "no answer");
}

#[test]
fn an_event_that_ends_no_command_names_no_send() {
    let (mut core, now) = settled_core();
    core.handle(slash_boop("alex"), now);
    let (_, note) = core.handle_traced(Event::Tick, now + Duration::from_secs(1));
    assert_eq!(note.ended, Vec::<Instant>::new());
}

fn answers(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::EditResponse { .. }))
        .collect()
}

#[test]
fn a_read_from_before_a_reconnect_takes_no_line_of_the_new_member_list() {
    let (mut core, now) = settled_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let asked = core.handle(slash("online", 7, "t1"), now);
    assert!(asked.contains(&Action::SendInGame("g online".into())));
    let mut actions = core.handle(Event::Disconnected(Side::Minecraft), at(1));
    actions.extend(core.handle(Event::Connected(Side::Minecraft), at(2)));
    actions.extend(core.handle(Event::Tick, at(3)));
    assert!(actions.contains(&Action::SendInGame("g members".into())));
    actions.extend(feed(&mut core, four_members(), at(4)));
    actions.extend(core.handle(Event::Tick, at(20)));
    let no_answer = result(
        interaction("t1"),
        "Online Members",
        "Hypixel did not answer.",
        RED,
    );
    assert_eq!(answers(&actions), [&no_answer]);
    let page = text(panel_of(&officer_opens(&mut core, at(21))));
    assert!(page.contains("\n4 members · "), "{page}");
}

#[test]
fn a_kick_that_went_out_right_before_a_disconnect_hears_at_once_that_no_answer_came() {
    let (mut core, now) = confirmed_kick(false);
    let at = |seconds| now + Duration::from_secs(seconds);
    let no_answer = "Hypixel did not answer.";
    let lost = core.handle(Event::Disconnected(Side::Minecraft), now);
    let answer = result(modal_interaction(), "Kick", no_answer, YELLOW);
    assert_eq!(answers(&lost), [&answer]);
    let audit = steve_kick("Kick", no_answer, YELLOW, 3);
    assert!(lost.contains(&audit), "{lost:?}");
    let back = core.handle(Event::Connected(Side::Minecraft), at(1));
    let mut after = sends_over_time(&mut core, back, at(1));
    assert!(!after.contains(&Action::SendInGame(format!("g kick {STEVE} spam"))));
    after.extend(core.handle(Event::Tick, at(20)));
    assert_eq!(answers(&after), Vec::<&Action>::new());
}
