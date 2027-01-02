use super::chat_uuids::line_from;
use super::fun::fun_core;
use super::*;

#[test]
fn text_that_hypixel_blocks_or_rewrites_goes_in_a_form_it_lets_through() {
    let cases = [
        // Captured: Hypixel let "Discord" through in guild chat.
        ("join our Discord", "join our Discord"),
        ("ez", "_ez"),
        ("gg EZ!", "gg _EZ!"),
        ("ezpz win", "ezp_z win"),
        ("easy breezy", "easy breezy"),
        ("192.168.0.1", "192,168,0,1"),
        (
            "leaking for 1 074 824 100 coins",
            "leaking for 1,074,824,100 coins",
        ),
        // Captured: Hypixel let these numbers through in guild chat, and did not mute.
        ("call 123456789012 now", "call 123456789012 now"),
        ("192168001001", "192168001001"),
        ("id 816437322781949972", "id 816437322781949972"),
        ("three 10.20.30 groups stay", "three 10.20.30 groups stay"),
        ("level 539.23", "level 539.23"),
    ];
    for (content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [gc(&format!("Alice: {expected}"))],
            "{content}"
        );
    }
}

#[test]
fn a_player_name_with_many_digits_stays_whole_in_an_answer() {
    for name in ["123456789023", "Bob_123456789012", "1234567890123456"] {
        let (mut core, now) = fun_core(settings(), &[(2, 0)]);
        let text = format!("Guild > [VIP] {name} [Member]: !coinflip");
        let actions = core.handle(line_from(ALEX, &text), now);
        let expected = gc(&format!("{name} flipped heads."));
        assert_eq!(sends_over_time(&mut core, actions, now), [expected]);
    }
}

#[test]
fn a_long_message_reaches_the_game_in_four_parts_at_most() {
    let (mut core, now) = ready_core();
    let content = "word ".repeat(400);
    let actions = core.handle(discord_with_id(1, content.trim()), now);
    assert!(
        actions.contains(&Action::AddReaction {
            channel: GUILD_CHANNEL,
            message: NonZeroU64::new(1).unwrap(),
            emoji: ReactionEmoji::Unicode("✂️"),
        }),
        "{actions:?}"
    );
    let sent: Vec<String> = echoed_parts(&mut core, actions, now)
        .into_iter()
        .filter_map(|action| match action {
            Action::SendInGame(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert!(sent[3].ends_with('…'), "{}", sent[3]);
}

#[test]
fn guild_chat_turned_off_is_turned_on_again() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    // Captured from Hypixel after /guild toggle.
    let reply =
        "You cannot send guild chat with your guild chat disabled! Use /g toggle to enable it!";
    let actions = core.handle(line(reply), now);
    assert!(actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
    assert!(
        actions.contains(&bridge_alert(
            AlertKind::GuildChatTurnedOn,
            "Guild chat turned on again",
            YELLOW,
            &[("Reason", "Guild chat was off for the bridge account.")],
            3
        )),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame("g toggle".into()), online_line()]
    );
}

// A bridge whose guild chat is on or off in the game, and Hypixel's answer to each line.
struct Game {
    core: Core,
    start: Instant,
    on: bool,
    toggle_works: bool,
    sent: Vec<String>,
    alerts: usize,
}

impl Game {
    // Guild chat is off, and Hypixel refused the first of the messages.
    fn refused(messages: u64) -> Self {
        let (core, start) = settled_core();
        let mut game = Self {
            core,
            start,
            on: false,
            toggle_works: true,
            sent: Vec::new(),
            alerts: 0,
        };
        for id in 1..=messages {
            game.handle(0, discord_with_id(id, &format!("m{id}")));
        }
        game.sent.clear();
        game.handle(0, guild_chat_off());
        game
    }

    fn handle(&mut self, second: u64, event: Event) {
        let at = self.start + Duration::from_secs(second);
        for action in self.core.handle(event, at) {
            match action {
                Action::SendInGame(text) => self.sent.push(text),
                Action::Alert {
                    kind: AlertKind::GuildChatTurnedOn,
                    ..
                } => self.alerts += 1,
                _ => {}
            }
        }
    }

    fn play(&mut self, seconds: std::ops::RangeInclusive<u64>) {
        for second in seconds {
            let before = self.sent.len();
            self.handle(second, Event::Tick);
            for text in self.sent.split_off(before) {
                if text == TOGGLE {
                    self.on ^= self.toggle_works;
                }
                let answer = (text.strip_prefix("gc ")).map(|chat| {
                    if self.on {
                        echo(chat)
                    } else {
                        guild_chat_off()
                    }
                });
                self.sent.push(text);
                if let Some(answer) = answer {
                    self.handle(second, answer);
                }
            }
        }
    }

    // The online line goes out before a guild command can take its refusal, because the first tick
    // comes after the wait for guild chat.
    fn reconnect(&mut self, second: u64) {
        self.handle(second, Event::Connected(Side::Minecraft));
        self.play(second + 2..=second + 20);
    }

    // Without the lines that each login sends.
    fn sent_about_guild_chat(&self) -> Vec<&str> {
        let about = |line: &&str| [TOGGLE, ONLINE].contains(line);
        (self.sent.iter().map(String::as_str))
            .filter(about)
            .collect()
    }
}

const TOGGLE: &str = "g toggle";
const ONLINE: &str = "gc Bridge is online.";

fn guild_chat_off() -> Event {
    line("You cannot send guild chat with your guild chat disabled! Use /g toggle to enable it!")
}

#[test]
fn three_refused_lines_turn_guild_chat_on_once_ahead_of_the_lines_that_wait() {
    let mut game = Game::refused(3);
    // Two refusals come late: one before the toggle goes out, one while it is on its way.
    game.handle(0, guild_chat_off());
    game.play(1..=1);
    game.handle(1, guild_chat_off());
    game.play(2..=8);
    assert_eq!(game.sent, [TOGGLE, ONLINE, "gc Alice: m2", "gc Alice: m3"]);
    assert_eq!(game.alerts, 1);
}

#[test]
fn a_refused_online_line_turns_guild_chat_on_once_more() {
    let mut game = Game::refused(2);
    // Somebody turned guild chat on by hand, so the first toggle turns it off.
    game.on = true;
    game.play(1..=8);
    assert_eq!(game.sent, [TOGGLE, ONLINE, TOGGLE, ONLINE, "gc Alice: m2"]);
    assert_eq!(game.alerts, 2);
}

#[test]
fn an_online_line_without_an_answer_ends_the_wait() {
    let mut game = Game::refused(1);
    for second in 1..=6 {
        game.handle(second, Event::Tick);
    }
    assert_eq!(game.sent, [TOGGLE, ONLINE]);
    game.handle(7, discord_with_id(2, "m2"));
    game.handle(7, guild_chat_off());
    game.play(8..=12);
    assert_eq!(game.sent, [TOGGLE, ONLINE, "gc Alice: m2", TOGGLE, ONLINE]);
    assert_eq!(game.alerts, 2);
}

// Without a pause, the toggles would hold up each command and message for good.
#[test]
fn a_toggle_that_does_not_help_goes_twice_and_again_at_the_next_check() {
    let mut game = Game::refused(3);
    game.toggle_works = false;
    game.play(1..=290);
    assert_eq!(
        game.sent,
        [
            TOGGLE,
            ONLINE,
            TOGGLE,
            ONLINE,
            "gc Alice: m2",
            "gc Alice: m3"
        ]
    );
    assert_eq!(game.alerts, 2);
    game.sent.clear();
    game.toggle_works = true;
    game.play(291..=900);
    assert_eq!(game.sent, [ONLINE, TOGGLE, ONLINE]);
    assert_eq!(game.alerts, 3);
}

#[test]
fn a_toggle_that_helped_does_not_count_against_the_next_one() {
    let mut game = Game::refused(1);
    game.play(1..=8);
    for id in 2..=3 {
        let second = 10 * id;
        game.on = false;
        game.handle(second, discord_with_id(id, &format!("m{id}")));
        game.handle(second, guild_chat_off());
        game.play(second + 1..=second + 8);
    }
    assert_eq!(game.sent_about_guild_chat(), [TOGGLE, ONLINE].repeat(3));
    assert_eq!(game.alerts, 3);
}

#[test]
fn a_member_list_during_the_pause_keeps_the_next_check() {
    let mut game = Game::refused(1);
    game.toggle_works = false;
    game.play(1..=10);
    // The bridge reads the member list after this refusal.
    game.handle(10, line("You must be in a guild to use this command!"));
    game.play(11..=12);
    assert_eq!(game.sent.last().map(String::as_str), Some("g members"));
    feed_online_list(&mut game.core, game.start + Duration::from_secs(12));
    game.sent.clear();
    game.toggle_works = true;
    game.play(13..=320);
    assert_eq!(game.sent_about_guild_chat(), [ONLINE, TOGGLE, ONLINE]);
}

#[test]
fn a_new_connection_shows_first_whether_guild_chat_is_still_off() {
    for (on, expected) in [(false, vec![ONLINE, TOGGLE, ONLINE]), (true, vec![ONLINE])] {
        let mut game = Game::refused(1);
        game.handle(0, Event::Disconnected(Side::Minecraft));
        game.on = on;
        game.reconnect(20);
        assert_eq!(game.sent_about_guild_chat(), expected, "on: {on}");
        // One alert came before the disconnect.
        assert_eq!(game.alerts, 1 + usize::from(!on), "on: {on}");
    }
}

#[test]
fn a_new_connection_ends_the_pause_of_the_toggles() {
    let mut game = Game::refused(1);
    game.toggle_works = false;
    game.play(1..=10);
    game.handle(20, Event::Disconnected(Side::Minecraft));
    game.sent.clear();
    game.toggle_works = true;
    game.reconnect(21);
    assert_eq!(game.sent_about_guild_chat(), [ONLINE, TOGGLE, ONLINE]);
}
