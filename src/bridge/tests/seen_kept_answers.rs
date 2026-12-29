use super::live_answers::told;
use super::lookups::{answers, prefix_from, uuid};
use super::members_page::fetches;
use super::seen::{
    DISCONNECT, HIDDEN, LOGGED_OUT, OFFLINE, PLAYER, RECONNECT, STATUS, directory, in_skyblock, run,
};
use super::*;

#[test]
fn an_answer_counts_for_15_minutes() {
    let online = in_skyblock("hub");
    for (label, status, requests) in [
        ("online", online.as_str(), [&STATUS].as_slice()),
        ("offline", OFFLINE, &[&STATUS, &PLAYER]),
    ] {
        let (mut core, now) = settled_core_with(directory());
        let asks = prefix_from(7, "!seen Steve");
        let actions = run(&mut core, asks, status, LOGGED_OUT, now);
        assert_eq!(fetches(&actions), requests, "{label}");
        let at = |second| now + Duration::from_secs(second);
        let actions = core.handle(prefix_from(8, "!seen Steve"), at(15 * 60 - 1));
        assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{label}");
        assert_eq!(answers(&mut core, actions, at(15 * 60 - 1)).len(), 1);
        let actions = core.handle(prefix_from(9, "!seen Steve"), at(15 * 60 + 5));
        assert_eq!(fetches(&actions), [&STATUS], "{label}");
    }
}

// Hypixel says that Steve is online in the Hub of SkyBlock, and the bridge keeps that answer.
fn steve_is_in_the_hub(core: &mut Core, now: Instant) {
    let asks = prefix_from(7, "!seen Steve");
    let actions = run(core, asks, &in_skyblock("hub"), HIDDEN, now);
    let line = "Steve is currently online in SkyBlock (Hub)";
    assert_eq!(answers(core, actions, now), [gc(line)]);
}

// The kept answer, in the game and in the bridge channel.
fn kept_answer(core: &mut Core, now: Instant) -> (String, String) {
    let actions = core.handle(discord("Alice", "!seen Steve"), now);
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    told(shown_over_time(core, actions, now))
}

fn both(line: &str, post: &str) -> (String, String) {
    (format!("gc {line}"), post.into())
}

#[test]
fn a_logout_after_the_answer_shows_with_its_time() {
    let (mut core, now) = settled_core_with(directory());
    steve_is_in_the_hub(&mut core, now);
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Steve left."), at(60));
    let expected = both(
        "Steve was last logged out 9m ago on 2023-11-14 22:14 UTC",
        "**Steve** was last logged out <t:1700000063:R>, <t:1700000063:f>",
    );
    assert_eq!(kept_answer(&mut core, at(600)), expected);
    let actions = core.handle(prefix_from(8, "!seen Steve"), at(15 * 60 + 5));
    assert_eq!(fetches(&actions), [&STATUS]);
}

#[test]
fn a_logout_from_before_a_lost_connection_shows_too() {
    let (mut core, now) = settled_core_with(directory());
    steve_is_in_the_hub(&mut core, now);
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Steve left."), at(60));
    core.handle(DISCONNECT, at(120));
    core.handle(RECONNECT, at(180));
    let actions = core.handle(discord("Alice", "!seen Steve"), at(600));
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    let mut actions = shown_over_time(&mut core, actions, at(600));
    actions.extend(core.handle(Event::Tick, at(620)));
    let post = "**Steve** was last logged out <t:1700000063:R>, <t:1700000063:f>";
    assert_eq!(told(actions).1, post);
}

#[test]
fn the_latest_login_or_logout_after_the_answer_counts() {
    let online = in_skyblock("hub");
    for (label, status) in [("online", online.as_str()), ("offline", OFFLINE)] {
        let (mut core, now) = settled_core_with(directory());
        let asks = prefix_from(7, "!seen Steve");
        let actions = run(&mut core, asks, status, LOGGED_OUT, now);
        assert_eq!(answers(&mut core, actions, now).len(), 1, "{label}");
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(line("Guild > Steve left."), at(60));
        core.handle(line("Guild > Steve joined."), at(120));
        let expected = both("Steve is online.", "**Steve** is **online**.");
        assert_eq!(kept_answer(&mut core, at(180)), expected, "{label}");
        core.handle(line("Guild > Steve left."), at(240));
        let expected = both(
            "Steve was last logged out 6m ago on 2023-11-14 22:17 UTC",
            "**Steve** was last logged out <t:1700000243:R>, <t:1700000243:f>",
        );
        assert_eq!(kept_answer(&mut core, at(600)), expected, "{label}");
    }
}

// The logout shows the new name of a player whom the question names by the old one, and Mojang
// answers about the new name late.
#[test]
fn a_logout_from_before_the_answer_changes_nothing() {
    let (mut core, now) = settled_core_with(directory());
    core.handle(line("Guild > Stevie left."), now);
    let at = |seconds| now + Duration::from_secs(seconds);
    steve_is_in_the_hub(&mut core, at(5));
    let named = format!(r#"{{"id":"{STEVE}","name":"Stevie"}}"#);
    core.handle(fetched(uuid("stevie"), &named), at(6));
    let actions = core.handle(prefix_from(8, "!seen Stevie"), at(60));
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    let line = "Stevie is currently online in SkyBlock (Hub)";
    assert_eq!(answers(&mut core, actions, at(60)), [gc(line)]);
}

#[test]
fn a_logout_does_not_show_for_a_player_who_hides_their_status() {
    let (mut core, now) = settled_core_with(directory());
    let asks = prefix_from(7, "!seen Steve");
    let actions = run(&mut core, asks, OFFLINE, HIDDEN, now);
    let hidden = "Steve hides their online status on Hypixel.";
    assert_eq!(answers(&mut core, actions, now), [gc(hidden)]);
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Steve joined."), at(60));
    core.handle(line("Guild > Steve left."), at(120));
    assert_eq!(kept_answer(&mut core, at(180)), both(hidden, hidden));
}

// Hypixel says "offline" also for a player who hides their status, so only a new read can tell.
#[test]
fn a_logout_ends_an_answer_that_only_the_guild_calls_online() {
    let (mut core, now) = settled_core_with(directory());
    core.handle(line("Guild > Steve joined."), now);
    let asks = prefix_from(7, "!seen Steve");
    let actions = run(&mut core, asks, OFFLINE, HIDDEN, now);
    assert_eq!(answers(&mut core, actions, now), [gc("Steve is online.")]);
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Steve left."), at(60));
    let asks = prefix_from(8, "!seen Steve");
    let actions = run(&mut core, asks, OFFLINE, HIDDEN, at(120));
    assert_eq!(fetches(&actions), [&STATUS, &PLAYER]);
    let hidden = "Steve hides their online status on Hypixel.";
    assert_eq!(answers(&mut core, actions, at(120)), [gc(hidden)]);
}

#[test]
fn an_online_answer_shows_its_age_once_it_is_5_minutes_old() {
    let hub = in_skyblock("hub");
    let bed_wars = r#"{"success":true,"session":{"online":true,"gameType":"BEDWARS"}}"#;
    let no_game = r#"{"success":true,"session":{"online":true}}"#;
    for (status, seconds, game, bridge) in [
        (
            hub.as_str(),
            299,
            "Steve is currently online in SkyBlock (Hub)",
            "**Steve** is currently online in **SkyBlock** (**Hub**)",
        ),
        (
            &hub,
            300,
            "Steve was online 5 minutes ago in SkyBlock (Hub)",
            "**Steve** was online <t:1700000003:R> in **SkyBlock** (**Hub**)",
        ),
        (
            &hub,
            725,
            "Steve was online 12 minutes ago in SkyBlock (Hub)",
            "**Steve** was online <t:1700000003:R> in **SkyBlock** (**Hub**)",
        ),
        (
            bed_wars,
            725,
            "Steve was online 12 minutes ago in Bed Wars",
            "**Steve** was online <t:1700000003:R> in **Bed Wars**",
        ),
        (no_game, 299, "Steve is online.", "**Steve** is **online**."),
        (
            no_game,
            725,
            "Steve was online 12 minutes ago.",
            "**Steve** was online <t:1700000003:R>.",
        ),
    ] {
        let (mut core, now) = settled_core_with(directory());
        let asks = prefix_from(7, "!seen Steve");
        let actions = run(&mut core, asks, status, HIDDEN, now);
        assert_eq!(answers(&mut core, actions, now).len(), 1);
        let later = now + Duration::from_secs(seconds);
        assert_eq!(kept_answer(&mut core, later), both(game, bridge));
    }
}

// The game is as old as the kept answer, so it goes with the age.
#[test]
fn an_old_answer_about_a_member_whom_the_bridge_sees_online_has_no_age_and_no_game() {
    for (seconds, game, bridge) in [
        (
            299,
            "Steve is currently online in SkyBlock (Hub)",
            "**Steve** is currently online in **SkyBlock** (**Hub**)",
        ),
        (300, "Steve is online.", "**Steve** is **online**."),
    ] {
        let (mut core, now) = settled_core_with(directory());
        core.handle(line("Guild > Steve joined."), now);
        steve_is_in_the_hub(&mut core, now);
        let later = now + Duration::from_secs(seconds);
        assert_eq!(kept_answer(&mut core, later), both(game, bridge));
    }
}

// Steve logs out while the bridge waits for Hypixel's answer about him, and maybe logs in again.
#[test]
fn a_logout_during_the_read_wins_over_an_online_answer_until_a_login() {
    let logged_out = both(
        "Steve was last logged out 9m ago on 2023-11-14 22:13 UTC",
        "**Steve** was last logged out <t:1700000004:R>, <t:1700000004:f>",
    );
    let online = both("Steve is online.", "**Steve** is **online**.");
    for (back, first, later) in [
        (
            false,
            "Steve was last logged out 1s ago on 2023-11-14 22:13 UTC",
            logged_out,
        ),
        (true, "Steve is currently online in SkyBlock (Hub)", online),
    ] {
        let (mut core, now) = settled_core_with(directory());
        let at = |seconds| now + Duration::from_secs(seconds);
        let asked = core.handle(prefix_from(7, "!seen Steve"), now);
        assert_eq!(fetches(&asked), [&STATUS]);
        core.handle(line("Guild > Steve left."), at(1));
        if back {
            core.handle(line("Guild > Steve joined."), at(1));
        }
        let answered = core.handle(fetched(STATUS, &in_skyblock("hub")), at(2));
        assert_eq!(fetches(&answered), [] as [&Fetch; 0]);
        assert_eq!(answers(&mut core, answered, at(2)), [gc(first)]);
        assert_eq!(kept_answer(&mut core, at(541)), later);
    }
}

// Mojang names the player of the logout line only while the read runs.
#[test]
fn a_logout_from_before_the_read_does_not_change_its_answer() {
    let (mut core, now) = settled_core_with(directory());
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Stevie left."), now);
    core.handle(prefix_from(7, "!seen Steve"), at(5));
    let named = format!(r#"{{"id":"{STEVE}","name":"Stevie"}}"#);
    core.handle(fetched(uuid("stevie"), &named), at(6));
    let answered = core.handle(fetched(STATUS, &in_skyblock("hub")), at(7));
    let line = "Steve is currently online in SkyBlock (Hub)";
    assert_eq!(answers(&mut core, answered, at(7)), [gc(line)]);
}

#[test]
fn a_logout_during_the_read_does_not_show_for_a_player_who_hides_their_status() {
    let (mut core, now) = settled_core_with(directory());
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(line("Guild > Steve joined."), now);
    core.handle(prefix_from(7, "!seen Steve"), at(1));
    core.handle(line("Guild > Steve left."), at(2));
    let offline = core.handle(fetched(STATUS, OFFLINE), at(3));
    assert_eq!(fetches(&offline), [&PLAYER]);
    let answered = core.handle(fetched(PLAYER, HIDDEN), at(4));
    let hidden = "Steve hides their online status on Hypixel.";
    assert_eq!(answers(&mut core, answered, at(4)), [gc(hidden)]);
}

// After a lost connection, the bridge no longer sees whether Steve is online.
#[test]
fn a_login_during_the_read_wins_over_the_logout_also_after_a_lost_connection() {
    let (mut core, now) = settled_core_with(directory());
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(prefix_from(7, "!seen Steve"), now);
    core.handle(line("Guild > Steve left."), at(1));
    core.handle(line("Guild > Steve joined."), at(2));
    let answered = core.handle(fetched(STATUS, &in_skyblock("hub")), at(3));
    assert_eq!(
        answers(&mut core, answered, at(3)),
        [gc("Steve is currently online in SkyBlock (Hub)")]
    );
    core.handle(DISCONNECT, at(120));
    core.handle(RECONNECT, at(180));
    let actions = core.handle(discord("Alice", "!seen Steve"), at(603));
    let mut actions = shown_over_time(&mut core, actions, at(603));
    actions.extend(core.handle(Event::Tick, at(620)));
    let post = "**Steve** was online <t:1700000006:R> in **SkyBlock** (**Hub**)";
    assert_eq!(told(actions).1, post);
}

// Hypixel can still name the logout before the one that the bridge saw, or one that it missed.
#[test]
fn the_later_logout_wins_when_both_the_bridge_and_hypixel_name_one() {
    let newer = r#"{"success":true,"player":{"lastLogout":1700000023000}}"#;
    for (player, ago) in [(LOGGED_OUT, "28s"), (newer, "9s")] {
        let (mut core, now) = settled_core_with(directory());
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(prefix_from(7, "!seen Steve"), now);
        core.handle(line("Guild > Steve left."), at(1));
        core.handle(fetched(STATUS, OFFLINE), at(28));
        let answered = core.handle(fetched(PLAYER, player), at(29));
        let line = format!("Steve was last logged out {ago} ago on 2023-11-14 22:13 UTC");
        assert_eq!(answers(&mut core, answered, at(29)), [gc(&line)]);
    }
}
