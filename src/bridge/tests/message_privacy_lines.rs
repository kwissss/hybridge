// What the other lines of the game and of the bridge do while a run is on its way.
use super::moderation::officer_slash;
use super::privacy_run::{CONFIRM, GOES_BACK, NOTHING, Run, STARTED, done};
use super::queries::{INFO, info_shown};
use super::raw_lines::{admin_raw, raw_settings};
use super::*;

const SET: &str = "Private Message Privacy is now set to None!";

fn asks_online() -> Event {
    slash_in(OTHER_CHANNEL, "online", None)
}

#[test]
fn the_confirmation_in_a_players_chat_counts_for_nothing() {
    let chat = [
        "[MVP+] Somebody: ",
        "Somebody: ",
        "● [MVP+] Somebody: ",
        "From [MVP+] Somebody: ",
        "Guild > [MVP+] Somebody [Member]: ",
        "Officer > [MVP+] Somebody [Member]: ",
        "Party > [MVP+] Somebody: ",
    ];
    for prefix in chat {
        let line = format!("{prefix}{SET}");
        let mut run = Run::in_menu("Low");
        run.line(&line);
        assert_eq!(run.wait(2000), ["click 37 in 1"], "{line}");
        run.line(&line);
        assert_eq!(run.menu(2, "None"), NOTHING, "{line}");
        run.line(&line);
        let seen = run.wait(5000);
        let result = format!(
            "Hypixel didn't confirm the click in 5 seconds. The menu showed None last. {GOES_BACK}"
        );
        assert_eq!(seen[1..3], done(&result), "{line}");
    }
}

#[test]
fn the_confirmation_is_no_line_of_a_guild_read() {
    let (mut core, now) = settled_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let mut actions = Vec::new();
    for text in INFO[..4].iter().chain(&[SET]).chain(&INFO[4..]) {
        actions.extend(core.handle(line(text), now));
    }
    assert_eq!(actions, [info_shown()]);
}

#[test]
fn lobby_chat_during_a_run_reaches_no_channel_and_runs_no_command() {
    let mut run = Run::in_menu("Low");
    run.event(asks_online());
    for text in [
        "[MVP+] Somebody: hello",
        "[MVP+] Somebody: !online",
        "Somebody: !status",
        "[MVP+] Somebody ●  ",
        "[MVP+] Somebody: ● !online",
        "[MVP+] Somebody: I gifted a rank to Steve!",
        "Somebody: The Guild has reached Level 9!",
        "[MVP+] Somebody joined the lobby!",
    ] {
        let actions = run.core.handle(line(text), run.now);
        assert!(
            (actions.iter()).all(|action| matches!(action, Action::LogUnhandled { .. })),
            "{text}: {actions:?}"
        );
    }
    assert_eq!(run.wait(1900), NOTHING);
}

#[test]
fn guild_commands_wait_for_the_arrival_in_limbo() {
    let mut run = Run::of(ranked_core_with((raw_settings(), ranked_kept())));
    assert_eq!(run.press(CONFIRM), [&format!("reply: {STARTED}"), "lobby"]);
    run.event(asks_online());
    run.event(officer_slash("mute", &["Steve", "1h"], "t2"));
    run.event(admin_raw("g motd"));
    assert_eq!(run.wait(1000), NOTHING);
    assert_eq!(run.event(Event::InLimbo(false)), ["privacy"]);
    run.wait(500);
    assert!(run.menu(1, "None").contains(&"limbo".into()));
    assert_eq!(run.wait(1000), NOTHING);
    // The commands of officers and admins go first.
    let mute = format!("g mute {STEVE} 1h");
    assert_eq!(run.event(Event::InLimbo(true)), [mute]);
    assert_eq!(run.wait(500), ["g motd"]);
    assert_eq!(run.wait(500), ["g online"]);
}

#[test]
fn a_member_whose_command_waits_15_seconds_learns_that_it_took_too_long() {
    let mut run = Run::in_menu("High");
    run.event(asks_online());
    let mut seen = Vec::new();
    for (container, value) in [(2, "Medium"), (3, "Low")] {
        seen.extend(run.wait(6000));
        run.line(&format!("Private Message Privacy is now set to {value}!"));
        seen.extend(run.menu(container, value));
    }
    seen.extend(run.wait(3000));
    assert_eq!(
        seen,
        [
            "click 37 in 1",
            "click 37 in 2",
            "click 37 in 3",
            "result: ❌\u{2002}The bridge took too long to send it. Try again."
        ]
    );
}

#[test]
fn a_run_waits_for_the_guild_reads_on_their_way() {
    let mut run = Run::of(ranked_core_with(ranked_kept()));
    assert_eq!(run.event(asks_online()), ["g online"]);
    assert_eq!(run.press(CONFIRM), [format!("reply: {STARTED}")]);
    // It waits behind the run, so the run does not wait for it.
    run.event(officer_slash("mute", &["Steve", "1h"], "t2"));
    assert_eq!(run.wait(2000), NOTHING);
    let answered = feed_online_list(&mut run.core, run.now);
    assert_eq!(sends(answered), [Action::SendInGame("lobby".into())]);
}

#[test]
fn guild_chat_from_discord_goes_out_during_a_run() {
    let mut run = Run::in_menu("Low");
    run.event(asks_online());
    assert_eq!(run.event(discord("Alice", "hi")), ["gc Alice: hi"]);
    run.line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hi");
    assert_eq!(run.wait(2000), ["click 37 in 1"]);
}

#[test]
fn another_lobby_during_a_run_changes_nothing() {
    let mut run = Run::in_menu("Low");
    assert_eq!(run.event(Event::InLimbo(false)), NOTHING);
    assert_eq!(run.wait(2000), ["click 37 in 1"]);
}

// Hypixel can send no location event for the return.
#[test]
fn guild_commands_go_out_again_60_seconds_after_a_run_that_nobody_saw_return() {
    let mut run = Run::in_lobby();
    run.wait(500);
    run.menu(1, "None");
    run.wait(50_000);
    run.event(asks_online());
    assert_eq!(run.wait(9900), NOTHING);
    assert_eq!(run.wait(100), ["g online"]);
}
