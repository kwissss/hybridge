// With relay.minecraft_names, the game shows a linked member by their Minecraft name.
use super::interaction_answers::slash_with;
use super::mentions::mentions;
use super::player_links::{directory_knows, id, link, mojang};
use super::reaction_bridge::{Bridge, POST, WAIT};
use super::*;

fn with_names(on: bool) -> Settings {
    settings().with_minecraft_names(on)
}

// Alice is member 9 in a message and member 7 in a slash command.
fn linked(player: &str) -> Kept {
    Kept {
        links: vec![link(9, player), link(8, "Bob")],
        player_names: directory_knows(&["Steve", "Bob"]),
        ..Kept::default()
    }
}

fn linked_by_slash(player: &str) -> Kept {
    Kept {
        links: vec![link(7, player), link(8, "Bob")],
        ..linked(player)
    }
}

fn unlinked() -> Kept {
    Kept {
        links: vec![link(8, "Bob")],
        ..linked("Steve")
    }
}

// The name of Alice for each kind of member and each value of the setting. The directory does not
// know Dave, whose UUID must not show.
fn names(linked: fn(&str) -> Kept) -> [(&'static str, bool, Kept, &'static str); 4] {
    [
        ("linked", true, linked("Steve"), "Steve"),
        ("no link", true, unlinked(), "Alice"),
        ("no known name", true, linked("Dave"), "Alice"),
        ("setting off", false, linked("Steve"), "Alice"),
    ]
}

#[test]
fn a_message_shows_the_minecraft_name_of_its_author() {
    for channel in [GUILD_CHANNEL, OFFICER_CHANNEL] {
        for (label, on, kept, name) in names(linked) {
            let (mut core, now) = connected_core_with((with_names(on), kept));
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                channel,
                ..message("hi")
            }));
            let start = if channel == GUILD_CHANNEL { "gc" } else { "oc" };
            assert_eq!(
                core.handle(event, now),
                [Action::SendInGame(format!("{start} {name}: hi"))],
                "{label}"
            );
        }
    }
}

#[test]
fn a_new_minecraft_name_shows_everywhere_once_mojang_gives_it() {
    let shown = |player: &str| {
        let mut kept = linked_by_slash("Steve");
        kept.player_names[0].name = "OldSteve".into();
        let mut bridge = Bridge::new((with_names(true), kept));
        bridge.handle(0, mojang(player));
        let said = bridge.handle(0, line("Guild > Bob: hi"));
        bridge.named(0, &said, Chat::Guild, POST);
        let reply = Event::DiscordMessage(Box::new(DiscordMessage {
            user: id(7),
            content: "hi <@7>".into(),
            reply_to: Some(Reply {
                author: user("Alice"),
                user: id(7),
                bridge_post: None,
                message: MESSAGE_ID,
            }),
            ..message("")
        }));
        bridge.reacts(0, super::reaction_bridge::reaction(7, "🔥", POST));
        let mut sent = Vec::new();
        for event in [reply, slash_with(GUILD_CHANNEL, "pick", &["<@7>, <@7>"])] {
            let actions = bridge.handle(0, event);
            sent.extend(sends(bridge.shown_back(0, actions)));
        }
        sent.extend(bridge.sends(100, 9000));
        (sent.into_iter())
            .filter(|action| matches!(action, Action::SendInGame(line) if line.contains("Steve")))
            .filter(|action| *action != gc("OldSteve is now Steve."))
            .collect::<Vec<_>>()
    };
    for (known, name) in [("Alex", "OldSteve"), ("Steve", "Steve")] {
        assert_eq!(
            shown(known),
            [
                gc(&format!("{name} [to] {name}: hi @{name}")),
                gc(&format!("{name}: /pick @{name}, @{name}")),
                gc(&format!("{name}, I pick @{name}.")),
                gc(&format!("{name} [to] Bob: reacted :fire:")),
            ],
            "{known}"
        );
    }
}

fn to_bob(author: DiscordUser, member: u64, bridge_post: Option<&str>) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        reply_to: Some(Reply {
            author,
            user: id(member),
            bridge_post: bridge_post.map(String::from),
            message: MESSAGE_ID,
        }),
        ..message("hi")
    }))
}

#[test]
fn a_reply_shows_the_minecraft_name_of_its_target() {
    let bot = |name: &str| DiscordUser {
        bot: true,
        ..user(name)
    };
    let robert = || user("Robert");
    let cases = [
        (
            "linked",
            true,
            to_bob(robert(), 8, None),
            "Steve [to] Bob: hi",
        ),
        (
            "no link",
            true,
            to_bob(robert(), 6, None),
            "Steve [to] Robert: hi",
        ),
        (
            "no known name",
            true,
            to_bob(robert(), 5, None),
            "Steve [to] Robert: hi",
        ),
        (
            "setting off",
            false,
            to_bob(robert(), 8, None),
            "Alice [to] Robert: hi",
        ),
        (
            "a card of the bridge",
            true,
            to_bob(bot("hybridge"), 77, Some("**Alex**")),
            "Steve [to] Alex: hi",
        ),
        (
            "a webhook's post as the player",
            true,
            to_bob(bot("[MVP+] Alex"), 78, None),
            "Steve [to] Alex: hi",
        ),
    ];
    for (label, on, event, expected) in cases {
        let mut kept = linked("Steve");
        kept.links.push(link(5, "Dave"));
        let (mut core, now) = connected_core_with((with_names(on), kept));
        assert_eq!(core.handle(event, now), [gc(expected)], "{label}");
    }
}

// Discord names each mentioned member but 8, whose name comes from the link alone.
#[test]
fn a_mention_shows_the_minecraft_name() {
    let named = &[(9, "Al"), (6, "Rob"), (5, "Davey")];
    let cases = [
        ("linked", true, "hi <@9>", "Steve: hi @Steve"),
        (
            "nickname form",
            true,
            "hi <@!9>, <@9>",
            "Steve: hi @Steve, @Steve",
        ),
        (
            "without a name from Discord",
            true,
            "hi <@8>",
            "Steve: hi @Bob",
        ),
        ("no link", true, "hi <@6>", "Steve: hi @Rob"),
        ("no known name", true, "hi <@5>", "Steve: hi @Davey"),
        (
            "setting off",
            false,
            "hi <@9> <@8>",
            "Alice: hi @Al @unknown",
        ),
        (
            "a role with the same ID",
            true,
            "hi <@&9>",
            "Steve: hi @unknown",
        ),
    ];
    for (label, on, content, expected) in cases {
        let mut kept = linked("Steve");
        kept.links.push(link(5, "Dave"));
        let (mut core, now) = connected_core_with((with_names(on), kept));
        assert_eq!(
            core.handle(mentions(content, named), now),
            [gc(expected)],
            "{label}"
        );
    }
}

#[test]
fn a_reaction_shows_the_minecraft_name_of_its_member() {
    for (label, on, kept, name) in names(linked_by_slash) {
        let mut bridge = Bridge::new((with_names(on), kept));
        bridge.steve_says(0, Chat::Guild, POST);
        bridge.reacts(
            0,
            Reaction {
                author: user("Alice"),
                ..super::reaction_bridge::reaction(7, "🔥", POST)
            },
        );
        assert_eq!(
            bridge.sends(100, WAIT + 500),
            [gc(&format!("{name} [to] Steve: reacted :fire:"))],
            "{label}"
        );
    }
}

#[test]
fn a_fun_command_shows_the_minecraft_name_in_its_line_and_its_answer() {
    let pick = "pick <@8>, <@8>";
    for (label, on, kept, name) in names(linked) {
        let (mut core, now) = settled_core_with((with_names(on), kept));
        let actions = core.handle(mentions(&format!("!{pick}"), &[(8, "Robert")]), now);
        let bob = if on { "Bob" } else { "Robert" };
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [
                gc(&format!("{name}: !pick @{bob}, @{bob}")),
                gc(&format!("{name}, I pick @{bob}.")),
            ],
            "{label}"
        );
    }
    for channel in [GUILD_CHANNEL, OTHER_CHANNEL] {
        for (label, on, kept, name) in names(linked_by_slash) {
            let (mut core, now) = settled_core_with((with_names(on), kept));
            let actions = core.handle(slash_with(channel, "pick", &["<@8>, <@8>"]), now);
            let label = format!("{label} in {channel}");
            let bob = if on { "Bob" } else { "unknown" };
            let text = format!("{name}, I pick @{bob}.");
            let shown = text.replace('@', "\\@");
            assert_eq!(
                actions[0],
                reply("t1", answer("Pick", &shown, GREEN), false),
                "{label}"
            );
            let sent = sends_over_time(&mut core, actions, now);
            let expected = [gc(&format!("{name}: /pick @{bob}, @{bob}")), gc(&text)];
            let expected = expected.into_iter().filter(|_| channel == GUILD_CHANNEL);
            assert_eq!(sent, expected.collect::<Vec<_>>(), "{label}");
        }
    }
}

#[test]
fn the_line_of_a_slash_command_shows_the_minecraft_names() {
    for (label, on, kept, name) in names(linked_by_slash) {
        let (mut core, now) = settled_core_with((with_names(on), kept));
        let bob = if on { "Bob" } else { "unknown" };
        let actions = core.handle(slash_with(GUILD_CHANNEL, "boop", &["<@8>"]), now);
        let sent = sends_over_time(&mut core, actions, now);
        let line = gc(&format!("{name}: /boop @{bob}"));
        assert_eq!(sent[0], line, "{label}");
    }
}

#[test]
fn a_filtered_word_in_a_minecraft_name_is_censored() {
    let settings = with_names(true).with_filtered_words(vec!["steve".into()]);
    let (mut core, now) = connected_core_with((settings, linked("Steve")));
    let sent = sends(core.handle(discord("Alice", "hi <@9>"), now));
    assert_eq!(sent, [gc("censored: hi @[censored]")]);
}
