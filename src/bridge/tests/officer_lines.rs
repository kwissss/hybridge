use super::boop::slash_boop;
use super::invite_ranks::{linked_officer, listed_core};
use super::invites::INVITED;
use super::join_requests::JOINED;
use super::members_page::{feed, four_members};
use super::moderation::{modal_interaction, officer_slash, press, result_refused, submit};
use super::motd::after;
use super::panel::panel_press;
use super::purge_kicks::reviewed;
use super::rank_limits::slash_as;
use super::*;

// What the game gets from a tick each half second up to and with the time, where Hypixel answers
// nothing, so each chat line holds the next line for 4 seconds.
fn sent_until(core: &mut Core, now: Instant, seconds: u64) -> Vec<Action> {
    (1..=seconds * 2)
        .flat_map(|half| sends(core.handle(Event::Tick, now + Duration::from_millis(half * 500))))
        .collect()
}

fn game(line: &str) -> Action {
    Action::SendInGame(line.into())
}

fn steve_kick() -> Action {
    game(&format!("g kick {STEVE} spam"))
}

// The officer only has to type the name to kick Steve.
fn kick_to_confirm(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ranked_core_with(start);
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    (core, now)
}

fn chat(core: &mut Core, ids: std::ops::RangeInclusive<u64>, now: Instant) {
    for id in ids {
        core.handle(discord_with_id(id, &format!("chat {id}")), now);
    }
}

#[test]
fn a_kick_goes_out_right_after_the_line_on_its_way_and_chat_keeps_its_order() {
    let (mut core, now) = kick_to_confirm(ranked_kept());
    chat(&mut core, 1..=6, now);
    core.handle(submit("Steve"), now);
    assert_eq!(
        sent_until(&mut core, now, 13),
        [
            steve_kick(),
            gc("Alice: chat 2"),
            gc("Alice: chat 3"),
            gc("Alice: chat 4"),
        ]
    );
}

// Hypixel's refusal names no command, so it answers the one that went out first.
#[test]
fn a_refusal_goes_to_the_kick_that_went_out_ahead_of_a_waiting_boop() {
    let (mut core, now) = kick_to_confirm(ranked_kept());
    chat(&mut core, 1..=1, now);
    core.handle(slash_boop("alex"), now);
    core.handle(submit("Steve"), now);
    assert_eq!(
        sent_until(&mut core, now, 5),
        [steve_kick(), game("boop alex")]
    );
    let refusal = "Can't find a player by the name of 'Steve'";
    let answered = core.handle(line(refusal), now + Duration::from_secs(5));
    let kick = result_refused(modal_interaction(), refusal);
    assert!(answered.contains(&kick), "{answered:?}");
}

#[test]
fn each_command_for_officers_goes_ahead_of_waiting_chat_in_the_order_they_came() {
    // The guild's name is not known, so /leave reads it first.
    let (mut core, now) = ready_core_with(settings().with_raw_commands(true));
    chat(&mut core, 1..=2, now);
    let admin = |name, arguments: &[&str]| slash_as(name, arguments, &[ADMIN_ROLE]);
    for command in [
        admin("mute", &["everyone", "1h"]),
        admin("log", &[]),
        admin("raw", &["g party"]),
        admin("leave", &[]),
        admin("unmute", &["everyone"]),
    ] {
        core.handle(command, now);
    }
    assert_eq!(
        sent_until(&mut core, now, 7),
        [
            game("g mute everyone 1h"),
            game("g log"),
            game("g party"),
            game("g info"),
            game("g unmute everyone"),
            gc("Alice: chat 2"),
        ]
    );
}

// An officer's /setrank that came later must not go out first, or the rank of the invite would
// replace it.
#[test]
fn the_rank_of_an_invite_keeps_its_place_ahead_of_a_later_officers_command() {
    let (mut core, now) = listed_core(linked_officer());
    core.handle(officer_slash("invite", &["Steve", "veteran"], "t1"), now);
    sends_over_time(&mut core, vec![], now);
    core.handle(line(INVITED), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    chat(&mut core, 1..=2, joined);
    core.handle(line(JOINED), joined);
    let later = slash_as("mute", &["everyone", "1h"], &[ADMIN_ROLE]);
    core.handle(later, joined);
    assert_eq!(
        sent_until(&mut core, joined, 6),
        [
            game(&format!("g setrank {STEVE} Veteran")),
            game("g mute everyone 1h"),
            gc("Alice: chat 2"),
        ]
    );
}

#[test]
fn a_member_command_and_a_purge_kick_wait_behind_chat() {
    let (mut core, now) = reviewed();
    chat(&mut core, 1..=2, now);
    core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    core.handle(slash("quest", 9, "t1"), now);
    core.handle(slash_boop("alex"), now);
    assert_eq!(
        sent_until(&mut core, now, 11),
        [
            gc("Alice: chat 2"),
            game(&format!("g kick {ALEX} Did not meet the stay conditions")),
            game("g quest"),
            game("boop alex"),
        ]
    );
}

#[test]
fn the_member_list_after_a_login_goes_out_ahead_of_a_kick() {
    let (mut core, now) = kick_to_confirm(ranked_kept());
    core.handle(Event::Disconnected(Side::Minecraft), now);
    chat(&mut core, 1..=1, now);
    let login = core.handle(Event::Connected(Side::Minecraft), now);
    assert_eq!(sends(login), [limbo()]);
    core.handle(submit("Steve"), now);
    assert_eq!(
        sent_until(&mut core, now, 2),
        [game("g members"), online_line()]
    );
    // The kick waits until the list shows which guild it is.
    let listed = after(now, 3);
    feed(&mut core, four_members(), listed);
    assert_eq!(
        sent_until(&mut core, listed, 4),
        [steve_kick(), gc("Alice: chat 1")]
    );
}
