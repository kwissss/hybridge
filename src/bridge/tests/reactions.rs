use super::bans::ban;
use super::blank_marks::blank_core;
use super::mute_sync::mute;
use super::player_links::{id, link, mojang};
use super::reaction_bridge::{
    Bridge, POST, WAIT, channel_of, chat_text, reaction, results, seen, steve_known,
};
use super::*;

const LINE: &str = "Loaf [to] Steve: reacted :fire:";

fn as_the_player() -> Settings {
    settings().with_chat_look(ChatLook::AsPlayer)
}

fn in_chat(chat: Chat, text: &str) -> Action {
    Action::SendInGame(format!("{} {text}", chat.chat_prefix()))
}

#[test]
fn a_reaction_to_each_look_of_a_line_shows_in_the_chat_of_the_line() {
    type Look = (&'static str, fn() -> (Core, Instant));
    let looks: [Look; 3] = [
        ("card", || settled_core_with((settings(), steve_known()))),
        ("card with the blank mark", blank_core),
        ("post as the player", || {
            settled_core_with((as_the_player(), steve_known()))
        }),
    ];
    let emojis = [
        (ReactedEmoji::Unicode("🔥".into()), LINE),
        (
            ReactedEmoji::Unicode("🫩".into()),
            "Loaf [to] Steve: reacted :face_with_bags_under_eyes:",
        ),
        (
            ReactedEmoji::Custom("PepeLaugh".into()),
            "Loaf [to] Steve: reacted :PepeLaugh:",
        ),
    ];
    for (look, start) in looks {
        for chat in [Chat::Guild, Chat::Officer] {
            for (emoji, expected) in &emojis {
                let case = format!("{look}, {chat:?}, {emoji:?}");
                let (mut core, now) = start();
                let at = |ms| now + Duration::from_millis(ms);
                let said = core.handle(line(&format!("{} > Steve: hi", chat_text(chat))), now);
                let post = MessageRef {
                    channel: channel_of(chat),
                    message: id(POST),
                };
                core.handle(posted(&said, Some(post)), now);
                let emoji = match emoji {
                    ReactedEmoji::Unicode(emoji) => ReactedEmoji::Unicode(emoji.clone()),
                    ReactedEmoji::Custom(name) => ReactedEmoji::Custom(name.clone()),
                };
                let reacted = Reaction {
                    channel: channel_of(chat),
                    emoji,
                    ..reaction(7, "", POST)
                };
                let first = core.handle(Event::Reacted(Box::new(reacted)), at(1000));
                assert_eq!(sends(first), [], "{case}");
                assert_eq!(sends(core.handle(Event::Tick, at(3999))), [], "{case}");
                assert_eq!(
                    sends(core.handle(Event::Tick, at(4000))),
                    [in_chat(chat, expected)],
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn in_one_channel_for_both_chats_a_reaction_to_an_officer_line_shows_in_officer_chat_only() {
    let one_channel = settings().with_officer_channel(Some(GUILD_CHANNEL));
    let mut bridge = Bridge::new((one_channel, steve_known()));
    bridge.steve_says(0, Chat::Guild, 901);
    bridge.steve_says(0, Chat::Officer, POST);
    bridge.fire(100, 7);
    assert_eq!(bridge.sends(200, 9000), [in_chat(Chat::Officer, LINE)]);
}

#[test]
fn the_names_and_the_emoji_pass_the_filter_and_only_the_emoji_keeps_its_separators() {
    let filtered = settings().with_filtered_words(vec!["fire".into(), "loaf".into()]);
    let mut bridge = Bridge::new((filtered, steve_known()));
    bridge.steve_says(0, Chat::Guild, POST);
    let named = |name: &str| Reaction {
        author: user(name),
        ..reaction(7, "🔥", POST)
    };
    bridge.reacts(0, named("a: Loaf > [x]"));
    assert_eq!(
        bridge.sends(100, 5000),
        [gc("a censored  x [to] Steve: reacted :[censored]:")]
    );
    let filtered = settings().with_filtered_words(vec!["bags".into()]);
    let mut bridge = Bridge::new((filtered, steve_known()));
    bridge.steve_says(0, Chat::Guild, POST);
    bridge.reacts(0, reaction(7, "🫩", POST));
    assert_eq!(
        bridge.sends(100, 5000),
        [gc(
            "Loaf [to] Steve: reacted :face_with_[censored]_under_eyes:"
        )]
    );
}

#[test]
fn a_reaction_names_the_member_without_the_emoji_that_the_game_does_not_show() {
    let cases = [
        ("🔥🔥", "alex_99 [to] Steve: reacted :fire:"),
        ("🔥 Alex 🔥", "Alex [to] Steve: reacted :fire:"),
        ("♥ Alex", "♥ Alex [to] Steve: reacted :fire:"),
    ];
    for (display_name, expected) in cases {
        let mut bridge = Bridge::with_line();
        let author = DiscordUser {
            username: "alex_99".into(),
            ..user(display_name)
        };
        let reacted = Reaction {
            author,
            ..reaction(7, "🔥", POST)
        };
        bridge.reacts(0, reacted);
        assert_eq!(bridge.sends(100, 5000), [gc(expected)], "{display_name}");
    }
}

#[test]
fn members_who_react_during_the_wait_join_its_line_and_later_ones_start_a_new_one() {
    let cases: [(&[u64], &str); 3] = [
        (&[7], LINE),
        (&[7, 8], "Loaf [to] Steve: reacted :fire: (+1 other)"),
        (
            &[7, 8, 9, 10],
            "Loaf [to] Steve: reacted :fire: (+3 others)",
        ),
    ];
    for (members, expected) in cases {
        let mut bridge = Bridge::with_line();
        bridge.fire(0, members[0]);
        for &member in &members[1..] {
            bridge.reacts(2999, reaction(member, "😂", POST));
        }
        // No tick came before the reaction that is too late.
        let late = bridge.fire(WAIT, 20);
        assert_eq!(results(&late), [ReactionResult::Started], "{members:?}");
        let sent = bridge.shown_back(WAIT, late);
        assert_eq!(sends(sent), [gc(expected)], "{members:?}");
        assert_eq!(
            bridge.sends(3500, 9000),
            [gc("Member 20 [to] Steve: reacted :fire:")],
            "{members:?}"
        );
    }
}

#[test]
fn a_member_gets_one_line_for_each_message() {
    let mut bridge = Bridge::with_line();
    bridge.steve_says(0, Chat::Guild, 901);
    bridge.fire(0, 7);
    bridge.reacts(100, reaction(7, "😂", POST));
    assert_eq!(bridge.sends(200, 5000), [gc(LINE)]);
    bridge.fire(5000, 7);
    bridge.reacts(5000, reaction(7, "🔥", 901));
    assert_eq!(bridge.sends(5100, 12_000), [gc(LINE)]);
}

#[test]
fn a_fourth_line_for_a_message_never_goes_out_and_a_reaction_joins_the_open_third() {
    let mut bridge = Bridge::with_line();
    for member in [11, 12] {
        let start = (member - 11) * 5000;
        bridge.fire(start, member);
        assert_eq!(bridge.sends(start + 100, start + 4900).len(), 1);
    }
    bridge.fire(10_000, 13);
    assert_eq!(results(&bridge.fire(11_000, 14)), [ReactionResult::Joined]);
    assert_eq!(
        bridge.sends(11_100, 14_900),
        [gc("Member 13 [to] Steve: reacted :fire: (+1 other)")]
    );
    assert_eq!(results(&bridge.fire(15_000, 15)), [ReactionResult::Capped]);
    assert_eq!(bridge.sends(15_100, 25_000), []);
}

// The three lines count, also when Hypixel refused each one for good.
#[test]
fn a_lost_line_counts_as_one_of_the_three() {
    let mut bridge = Bridge::with_line();
    for member in [11, 12, 13] {
        let start = (member - 11) * 5000;
        bridge.fire(start, member);
        let sent = bridge.handle(start + WAIT, Event::Tick);
        assert_eq!(sends(sent).len(), 1);
        bridge.handle(start + WAIT, line(REJECTIONS[1]));
    }
    bridge.fire(15_000, 14);
    assert_eq!(bridge.sends(15_100, 25_000), []);
}

#[test]
fn a_reaction_that_does_not_count_does_nothing() {
    let answer_as_the_player = || {
        let mut bridge = Bridge::new((as_the_player(), steve_known()));
        let said = bridge.handle(0, line("Guild > Steve: !status"));
        bridge.named(0, &said, Chat::Guild, 901);
        let answer = bridge.shown_back(0, said);
        let answer: Vec<Action> = (answer.into_iter())
            .filter(|action| matches!(action, Action::Post { .. }))
            .skip(1)
            .collect();
        bridge.named(0, &answer, Chat::Guild, POST);
        bridge
    };
    let bot = Reaction {
        author: DiscordUser {
            bot: true,
            ..user("Hybridge")
        },
        ..reaction(7, "🔥", POST)
    };
    let moved = || {
        let mut bridge = Bridge::with_line();
        bridge.admin(0, "set:discord.guild_channel", &["99"]);
        bridge
    };
    let muted_account = || {
        let mut bridge = Bridge::with_line();
        bridge.handle(0, discord("Alice", "hi"));
        bridge.handle(0, line("You're currently guild muted for 59m 59s!"));
        bridge
    };
    let notice = || {
        let mut bridge = Bridge::new(steve_known());
        let said = bridge.handle(0, line("Guild > Steve joined."));
        bridge.named(0, &said, Chat::Guild, POST);
        bridge
    };
    let plain = || reaction(7, "🔥", POST);
    let cases: [(&str, Bridge, Reaction); 7] = [
        (
            "the message of a member",
            Bridge::with_line(),
            reaction(7, "🔥", MESSAGE_ID.get()),
        ),
        ("the answer to a command", answer_as_the_player(), plain()),
        ("a notice", notice(), plain()),
        ("a bot", Bridge::with_line(), bot),
        ("a muted bridge account", muted_account(), plain()),
        ("no bridge channel anymore", moved(), plain()),
        (
            "the switch is off",
            {
                let off = settings().with_reactions(false);
                let mut bridge = Bridge::new((off, steve_known()));
                bridge.steve_says(0, Chat::Guild, POST);
                bridge
            },
            plain(),
        ),
    ];
    for (case, mut bridge, reaction) in cases {
        bridge.sends(100, 900);
        let reacted = bridge.reacts(1000, reaction);
        assert_eq!(seen(&reacted), [], "{case}");
        assert_eq!(bridge.sends(1100, 9000), [], "{case}");
    }
    // The same steps with a reaction that counts.
    let mut bridge = Bridge::with_line();
    bridge.sends(100, 900);
    assert_eq!(seen(&bridge.fire(1000, 7)).len(), 1);
    assert_eq!(bridge.sends(1100, 9000), [gc(LINE)]);
}

// Member 9 is linked to Alex.
fn with_alex(change: impl FnOnce(Kept) -> Kept) -> Bridge {
    let kept = Kept {
        links: vec![link(9, "Alex")],
        ..steve_known()
    };
    let mut bridge = Bridge::new(change(kept));
    bridge.steve_says(0, Chat::Guild, POST);
    bridge
}

#[test]
fn a_banned_or_muted_member_gets_no_line_and_no_reply() {
    let banned = |kept| Kept {
        bans: vec![Ban {
            uuid: ALEX,
            ..ban("griefing", None)
        }],
        ..kept
    };
    let muted = |kept| Kept {
        mutes: vec![mute(ALEX, 3600, &[])],
        ..kept
    };
    let cases: [(ReactionResult, Bridge); 2] = [
        (ReactionResult::Banned, with_alex(banned)),
        (ReactionResult::Muted, with_alex(muted)),
    ];
    for (result, mut bridge) in cases {
        for ms in [0, 100] {
            let reacted = without_saves(bridge.fire(ms, 9));
            assert_eq!(results(&reacted), [result]);
            assert_eq!(reacted.len(), 1, "{reacted:?}");
        }
        assert_eq!(bridge.sends(200, 9000), [], "{result:?}");
    }
    let mut bridge = with_alex(|kept| kept);
    bridge.fire(0, 9);
    assert_eq!(bridge.sends(200, 9000).len(), 1);
}

#[test]
fn a_reaction_to_an_old_line_does_nothing() {
    let newer = |count: u64| {
        let mut bridge = Bridge::with_line();
        // Half of them are players' lines, and half are members' messages.
        for at in 0..count {
            if at % 2 == 0 {
                bridge.handle(0, line("Guild > Steve: more"));
            } else {
                bridge.handle(0, discord_with_id(5000 + at, "hello"));
            }
        }
        // Neither the other chat, an answer, nor a message without text counts.
        bridge.handle(0, line("Officer > Steve: hi"));
        bridge.handle(0, discord_with_id(6000, ""));
        bridge.handle(0, slash("status", 7, "t1"));
        bridge.sends(100, 14_900);
        bridge
    };
    let ten_minutes = 600_000;
    let cases = [
        ("19 newer lines", newer(19), 15_000, ReactionResult::Started),
        ("20 newer lines", newer(20), 15_000, ReactionResult::Old),
        (
            "just before 10 minutes",
            Bridge::with_line(),
            ten_minutes - 1,
            ReactionResult::Started,
        ),
        (
            "10 minutes",
            Bridge::with_line(),
            ten_minutes,
            ReactionResult::Old,
        ),
    ];
    for (case, mut bridge, ms, result) in cases {
        assert_eq!(results(&bridge.fire(ms, 7)), [result], "{case}");
        let sent = bridge.sends(ms + 100, ms + 5000);
        let expected = (result == ReactionResult::Started).then(|| gc(LINE));
        let lines: Vec<Action> = (sent.into_iter())
            .filter(|action| *action == gc(LINE))
            .collect();
        assert_eq!(lines, Vec::from_iter(expected), "{case}");
    }
}

#[test]
fn a_player_without_a_known_name_gets_no_line() {
    let cases = [
        ("Mojang does not answer in time", None, false),
        (
            "Mojang knows no such player",
            Some(no_player("steve")),
            false,
        ),
        ("Mojang names the player", Some(mojang("Steve")), true),
    ];
    for (case, answer, named) in cases {
        let mut bridge = Bridge::new(settings());
        bridge.steve_says(0, Chat::Guild, POST);
        bridge.fire(0, 7);
        if let Some(answer) = answer {
            bridge.handle(WAIT - 1, answer);
        }
        let expected = named.then(|| gc(LINE));
        assert_eq!(bridge.sends(WAIT, 9000), Vec::from_iter(expected), "{case}");
    }
}

#[test]
fn the_switch_and_a_stop_drop_the_open_waits() {
    let change = |bridge: &mut Bridge, case: &str| match case {
        "the switch goes off" => {
            bridge.admin(1000, "toggle:relay.reactions", &[]);
        }
        "the switch goes off and on" => {
            bridge.admin(1000, "toggle:relay.reactions", &[]);
            bridge.admin(2000, "toggle:relay.reactions", &[]);
        }
        "a stop" => {
            bridge.handle(1000, Event::ShuttingDown(StopReason::Sigterm));
        }
        _ => {
            bridge.admin(1000, "toggle:commands.fun", &[]);
        }
    };
    let cases = [
        ("another switch goes off", vec![gc(LINE)]),
        ("the switch goes off", vec![]),
        ("the switch goes off and on", vec![]),
        ("a stop", vec![]),
    ];
    for (case, expected) in cases {
        let mut bridge = Bridge::with_line();
        bridge.fire(0, 7);
        change(&mut bridge, case);
        assert_eq!(bridge.sends(2100, 9000), expected, "{case}");
    }
}

// A ban, a mute, a deletion, or a new channel after the reaction does not stop its wait.
#[test]
fn what_happens_after_the_reaction_does_not_stop_its_line() {
    let mut bridge = Bridge::with_line();
    bridge.fire(0, 7);
    bridge.handle(500, Event::MessagesDeleted(vec![id(POST)]));
    bridge.admin(1000, "set:discord.guild_channel", &["99"]);
    assert_eq!(bridge.sends(1100, 9000), [gc(LINE)]);
}
