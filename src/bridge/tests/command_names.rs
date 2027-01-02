use super::bans::ban;
use super::named_players::command_of;
use super::player_links::link;
use super::*;

fn noted(settings: Settings, event: Event) -> Option<&'static str> {
    let (mut core, now) = ready_core_with((settings, knows_steve()));
    core.handle_traced(event, now).1.command
}

// What a player types, and the name for the trace, in the game and in a bridge channel.
const TYPED: [(&str, Option<&str>); 22] = [
    ("!level", Some("level")),
    ("!LEVEL Alex", Some("level")),
    ("!level.....", Some("level")),
    ("!lvl Alex", Some("level")),
    ("!8ball Will it rain?", Some("8ball")),
    ("!f7 Alex", Some("floor")),
    ("!dice", Some("dice")),
    ("!dice stats", Some("dicestats")),
    ("!invite Alex", Some("invite")),
    // The chats do not take these.
    ("!floor", Some("floor")),
    ("!list", Some("list")),
    ("!kick Alex", Some("kick")),
    ("!config", Some("config")),
    ("!raw /g online", Some("raw")),
    ("!Dance Alex", Some("unknown")),
    ("!\u{e9}t\u{e9}", Some("unknown")),
    ("!!!", None),
    ("!", None),
    ("! level", None),
    ("!100", None),
    ("level", None),
    ("so !level", None),
];

#[test]
fn a_line_in_guild_or_officer_chat_notes_its_command() {
    for (text, name) in TYPED {
        for chat in ["Guild", "Officer"] {
            let event = line(&format!("{chat} > [VIP] Steve [Member]: {text}"));
            assert_eq!(noted(settings(), event), name, "{chat}: {text}");
        }
    }
}

#[test]
fn a_message_in_a_bridge_channel_notes_its_command() {
    for (text, name) in TYPED {
        for channel in [GUILD_CHANNEL, OFFICER_CHANNEL] {
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                channel,
                ..message(text)
            }));
            assert_eq!(noted(settings(), event), name, "{channel}: {text}");
        }
    }
}

#[test]
fn a_command_that_is_off_or_cools_down_is_noted_too() {
    let off = || {
        settings()
            .with_fun_commands(false)
            .with_game_commands(false)
    };
    let dice = "Guild > [VIP] Steve [Member]: !dice";
    for event in [
        line(dice),
        discord("Alice", "!dice"),
        command_of(7, "dice", &[]),
    ] {
        let label = format!("{event:?}");
        assert_eq!(noted(off(), event), Some("dice"), "{label}");
    }
    let (mut core, now) = ready_core_with(knows_steve());
    for _ in 0..2 {
        assert_eq!(core.handle_traced(line(dice), now).1.command, Some("dice"));
    }
}

#[test]
fn a_command_of_a_banned_member_is_noted_too() {
    let (mut core, now) = ready_core_with(Kept {
        links: vec![link(9, "Steve")],
        bans: vec![ban("griefing", None)],
        ..knows_steve()
    });
    let (actions, note) = core.handle_traced(discord("Alice", "!level"), now);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    assert_eq!(note.command, Some("level"));
}

#[test]
fn a_slash_command_notes_its_name_and_never_one_that_the_bridge_does_not_have() {
    for (name, expected) in [
        ("nextrank", "nextrank"),
        ("kick", "kick"),
        ("config", "config"),
        ("raw", "raw"),
        ("dance", "unknown"),
    ] {
        let event = command_of(7, name, &[]);
        assert_eq!(noted(settings(), event), Some(expected), "{name}");
    }
}

#[test]
fn a_text_that_runs_no_command_notes_none() {
    let forwarded = Event::DiscordMessage(Box::new(DiscordMessage {
        forwarded: true,
        ..message("!level")
    }));
    let elsewhere = Event::DiscordMessage(Box::new(DiscordMessage {
        channel: LOG_CHANNEL,
        ..message("!level")
    }));
    let mut from_bot = message("!level");
    from_bot.author.bot = true;
    let own = line("Guild > TIDEWATERRRRRRRR [Member]: !level");
    for (event, name) in [
        (discord("Alice", "!level"), Some("level")),
        (forwarded, None),
        (elsewhere, None),
        (Event::DiscordMessage(Box::new(from_bot)), None),
        (own, None),
        (Event::Tick, None),
    ] {
        let label = format!("{event:?}");
        assert_eq!(noted(settings(), event), name, "{label}");
    }
}

#[test]
fn a_lookup_that_runs_a_command_later_notes_no_command() {
    let (mut core, now) = ready_core();
    let typed = line("Guild > [VIP] Steve [Member]: !status");
    assert_eq!(core.handle_traced(typed, now).1.command, Some("status"));
    let (_, note) = core.handle_traced(player_links::mojang("Steve"), now);
    assert_eq!(note.command, None);
}

#[test]
fn another_prefix_finds_the_commands_too() {
    let prefixed = || settings().with_command_prefix("?".into());
    for (text, name) in [
        ("?lvl", Some("level")),
        ("?dance", Some("unknown")),
        ("???", None),
        ("!lvl", None),
    ] {
        let event = discord("Alice", text);
        assert_eq!(noted(prefixed(), event), name, "{text}");
    }
}
