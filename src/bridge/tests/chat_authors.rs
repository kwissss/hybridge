use super::auto_links::mojang;
use super::*;

const LINK_FIRST: &str = "Link your Minecraft account first, with /link on Discord.";

// Each in-game command and what it does once the player directory names its author, Steve, who
// has no link. A lookup without a name goes on to Hypixel by the author's UUID.
fn commands() -> Vec<(&'static str, Action)> {
    vec![
        (
            "!help",
            gc(
                "The commands are !level (!lvl), !skills (!skill, !sa), !catacombs (!cata, !dungeons), !slayer (!slayers), !online, !boop (!bp), !status, !help, !link, !unlink, !inactivity and !back.",
            ),
        ),
        (
            "!status",
            gc("Hypixel connected, Discord connected, up 2s."),
        ),
        ("!online", Action::SendInGame("g online".into())),
        ("!boop alex", Action::SendInGame("boop alex".into())),
        ("!level", Action::Fetch(Fetch::Profiles(STEVE))),
        ("!skills", Action::Fetch(Fetch::Profiles(STEVE))),
        ("!catacombs", Action::Fetch(Fetch::Profiles(STEVE))),
        ("!slayer", Action::Fetch(Fetch::Profiles(STEVE))),
        (
            "!link",
            gc("Run /link on Discord to get a code, then type !link <code> here."),
        ),
        ("!unlink", gc("Steve is not linked to Discord.")),
        ("!inactivity 2w", gc(LINK_FIRST)),
        ("!back", gc(LINK_FIRST)),
    ]
}

// The actions of the event and of 5 seconds after it, in which the send queue lets the
// answers out.
fn over_time(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(event, now);
    for second in 1..=5 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    actions
}

fn command_line(command: &str) -> Event {
    line(&format!("Guild > [VIP] Steve [Member]: {command}"))
}

#[test]
fn every_game_command_waits_for_its_authors_uuid() {
    for (command, expected) in commands() {
        let (mut core, now) = ready_core();
        let actions = core.handle(command_line(command), now);
        assert!(
            actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{command}: {actions:?}"
        );
        assert!(!actions.contains(&expected), "{command}: {actions:?}");
        let actions = over_time(&mut core, mojang("Steve"), now);
        assert!(actions.contains(&expected), "{command}: {actions:?}");
    }
}

#[test]
fn every_game_command_of_an_author_whom_mojang_cannot_name_answers_so() {
    for (command, expected) in commands() {
        let (mut core, now) = ready_core();
        core.handle(command_line(command), now);
        let actions = over_time(&mut core, no_player("steve"), now);
        assert!(!actions.contains(&expected), "{command}: {actions:?}");
        assert_eq!(
            sends(actions),
            [gc("No player is named Steve.")],
            "{command}"
        );
    }
}

const POST: NonZeroU64 = NonZeroU64::new(900).unwrap();

fn uuid_fetches(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Fetch(Fetch::UuidOfName(_))))
        .count()
}

// Discord can name the post of a webhook before or after Mojang names its author.
#[test]
fn a_reply_to_a_player_post_names_the_author_whom_the_line_looked_up() {
    for mojang_first in [false, true] {
        let (mut core, now) = ready_core_with(settings().with_chat_look(ChatLook::AsPlayer));
        core.handle(command_line("hi all"), now);
        if mojang_first {
            core.handle(mojang("Steve"), now);
        }
        let later = now + Duration::from_secs(1);
        let actions = core.handle(Event::Tick, later);
        let post = MessageRef {
            channel: GUILD_CHANNEL,
            message: POST,
        };
        let named = core.handle(posted(&actions, Some(post)), later);
        assert_eq!(uuid_fetches(&named), 0, "{named:?}");
        if !mojang_first {
            core.handle(mojang("Steve"), later);
        }
        let reply = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(Reply {
                author: DiscordUser {
                    display_name: "Steve".into(),
                    username: "Steve".into(),
                    bot: true,
                },
                bridge_post: None,
                message: POST,
            }),
            ..message("hello")
        }));
        assert_eq!(
            sends(core.handle(reply, later)),
            [gc("Alice [to] Steve: hello")],
            "Mojang first: {mojang_first}"
        );
    }
}

// The card look with the time under the lines.
fn card_with_time() -> Settings {
    settings()
        .with_chat_look(ChatLook::Card)
        .with_chat_time(true)
}

#[test]
fn a_card_post_of_an_unknown_author_waits_for_the_head_from_the_lines_lookup() {
    let (mut core, now) = ready_core_with(card_with_time());
    let head = HeadEmoji {
        name: STEVE.as_str().into(),
        id: NonZeroU64::new(77).unwrap(),
    };
    core.handle(Event::HeadEmojis(Some(vec![head])), now);
    core.handle(command_line("hi all"), now);
    let later = now + Duration::from_secs(1);
    let held = core.handle(Event::Tick, later);
    assert_eq!(uuid_fetches(&held), 0, "{held:?}");
    assert!(
        !held
            .iter()
            .any(|action| matches!(action, Action::PostChat(_))),
        "{held:?}"
    );
    let expected = Card {
        color: Some(GRAY),
        spaced: true,
        sections: vec![
            format!("<:{STEVE}:77>\u{2002}**Steve**"),
            "hi all".into(),
            "-# <t:1700000002:t>".into(),
        ],
        ..notification("", GRAY)
    };
    assert_eq!(
        without_saves(core.handle(mojang("Steve"), later)),
        [Action::PostChat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Card(expected),
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        })]
    );
}

fn head_card_post(head: Option<CardHead>) -> Action {
    let card = Card {
        color: Some(GRAY),
        head,
        spaced: true,
        sections: vec![
            "**Steve**".into(),
            "hi all".into(),
            "-# <t:1700000002:t>".into(),
        ],
        ..notification("", GRAY)
    };
    Action::PostChat(ChatPost {
        channel: GUILD_CHANNEL,
        lines: RelayedLines::Card(card),
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    })
}

// The thumbnail needs the author's UUID and no head emoji, so the post waits for the lookup
// also before the bridge lists the head emojis.
#[test]
fn a_head_card_post_of_an_unknown_author_waits_for_the_thumbnail_from_the_lines_lookup() {
    let (mut core, now) = ready_core_with(card_with_time().with_card_head(HeadSize::Large));
    core.handle(command_line("hi all"), now);
    let later = now + Duration::from_secs(1);
    let held = core.handle(Event::Tick, later);
    assert!(
        !held
            .iter()
            .any(|action| matches!(action, Action::PostChat(_))),
        "{held:?}"
    );
    assert_eq!(
        without_saves(core.handle(mojang("Steve"), later)),
        [head_card_post(Some(CardHead::Thumbnail(STEVE)))]
    );
}

// Without a UUID, the post looks like a card without a head.
#[test]
fn a_head_card_post_goes_without_the_thumbnail_when_mojang_cannot_name_the_author_in_time() {
    let (mut core, now) = ready_core_with(card_with_time().with_card_head(HeadSize::Large));
    core.handle(command_line("hi all"), now);
    let later = now + Duration::from_secs(1);
    core.handle(Event::Tick, later);
    assert_eq!(
        without_saves(core.handle(no_player("steve"), later)),
        [head_card_post(None)]
    );

    let (mut core, now) = ready_core_with(card_with_time().with_card_head(HeadSize::Large));
    core.handle(command_line("hi all"), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    let early = now + Duration::from_millis(5900);
    assert_eq!(without_saves(core.handle(Event::Tick, early)), []);
    assert_eq!(
        without_saves(core.handle(Event::Tick, now + Duration::from_secs(6))),
        [head_card_post(None)]
    );
}

// The post goes out after Mojang found no player, in a style that names the player, with a
// head emoji or by a webhook's message ID.
#[test]
fn an_author_whom_mojang_cannot_name_costs_one_request_per_line() {
    let looks = [
        card_with_time(),
        settings()
            .with_chat_look(ChatLook::AsPlayer)
            .with_player_post(PlayerPost::Card),
        settings().with_chat_look(ChatLook::AsPlayer),
    ];
    for (index, look) in looks.into_iter().enumerate() {
        let (mut core, now) = ready_core_with(look);
        core.handle(Event::HeadEmojis(Some(Vec::new())), now);
        let mut actions = core.handle(command_line("hi all"), now);
        actions.extend(core.handle(no_player("steve"), now));
        let later = now + Duration::from_secs(1);
        let posts = core.handle(Event::Tick, later);
        if index > 0 {
            let post = MessageRef {
                channel: GUILD_CHANNEL,
                message: POST,
            };
            actions.extend(core.handle(posted(&posts, Some(post)), later));
        }
        actions.extend(posts);
        assert_eq!(uuid_fetches(&actions), 1, "{index}: {actions:?}");
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::PostChat(_) | Action::Post { .. })),
            "{index}: {actions:?}"
        );
    }
}

#[test]
fn the_cooldown_of_an_unknown_author_starts_once_the_directory_names_them() {
    let (mut core, now) = ready_core();
    core.handle(command_line("!status"), now);
    let first = over_time(&mut core, mojang("Steve"), now);
    assert_eq!(
        sends(first),
        [gc("Hypixel connected, Discord connected, up 2s.")]
    );
    let later = now + Duration::from_secs(6);
    let again = over_time(&mut core, command_line("!status"), later);
    assert_eq!(sends(again), []);
}
