// The player whom the trace note of an event names.
use super::accounts::unlink_slash;
use super::join_requests::REQUEST;
use super::moderation::press;
use super::player_directory::MOJANG_BOB;
use super::player_links::{MOJANG_STEVE, directory_knows, link, mojang};
use super::suggestions::typing;
use super::unhandled_lines::LOGIN_MOTD;
use super::*;

fn named(uuid: PlayerUuid, name: &str) -> Option<NamedPlayer> {
    Some(NamedPlayer {
        uuid: Some(uuid),
        name: Some(name.into()),
    })
}

fn steve() -> Option<NamedPlayer> {
    named(STEVE, "Steve")
}

fn noted(core: &mut Core, event: Event, now: Instant) -> Option<NamedPlayer> {
    core.handle_traced(event, now).1.player
}

#[test]
fn a_line_names_its_author_or_the_player_whom_it_is_about() {
    for text in [
        "Guild > [VIP] Steve [Member]: hi",
        "Guild > [VIP] Steve [Member]: !level Alex",
        "Officer > [VIP] Steve [Officer]: hi",
        "Guild > Steve joined.",
        "Guild > Steve left.",
        "[VIP] Steve joined the guild!",
        "[VIP] Steve left the guild!",
        "[VIP] Steve was kicked from the guild by [MVP+] Alex!",
        "[VIP] Steve was promoted from Member to Officer",
        "[MVP+] Alex has muted [VIP] Steve for 1h",
        "Guild > [MVP++] Alex gifted the MVP+ rank to Steve!",
        REQUEST,
    ] {
        let (mut core, now) = ready_core_with(Kept {
            player_names: directory_knows(&["Steve", "Alex"]),
            ..Kept::default()
        });
        assert_eq!(noted(&mut core, line(text), now), steve(), "{text}");
    }
}

#[test]
fn a_line_from_a_name_without_a_known_uuid_has_only_the_name() {
    let (mut core, now) = ready_core();
    let player = noted(&mut core, line("Guild > [VIP] Steve [Member]: hi"), now);
    let only_name = NamedPlayer {
        uuid: None,
        name: Some("Steve".into()),
    };
    assert_eq!(player, Some(only_name));
}

#[test]
fn only_a_line_about_a_player_names_one() {
    let nobody = [
        "The Guild has reached Level 50!",
        "[MVP+] Lanternmoth joined the lobby!",
        "From [MVP+] Lanternmoth: Steve left the guild!",
        "You cannot say the same message twice!",
        "Hello, Steve left the guild!",
        // Staff choose the words of the MOTD, which `/g motd list` shows like this.
        "| 1. Steve left the guild!",
        "| 1. Alex has muted everyone in 2026",
        // So does Hypixel's answer to a saved line.
        "Set line #1 to 'Alex has muted banana for fun'!",
        "Set line #2 to 'Say hi to Bob who joined the guild!'!",
        "",
    ];
    let cases = nobody.map(|text| (text, None));
    for (text, player) in [("Guild > Steve left.", steve())].into_iter().chain(cases) {
        let (mut core, now) = ready_core_with(knows_steve());
        assert_eq!(noted(&mut core, line(text), now), player, "{text}");
    }
}

// Staff choose the words of the MOTD.
#[test]
fn a_line_of_the_motd_at_login_names_no_player() {
    let (mut core, now) = ready_core_with(knows_steve());
    for text in &LOGIN_MOTD[..2] {
        core.handle(line(text), now);
    }
    let player = noted(&mut core, line("Alex has muted everyone in 2026"), now);
    assert_eq!(player, None);
}

// Member 7 is linked to Steve, and member 8 has no link.
pub(crate) fn linked_core() -> (Core, Instant) {
    ready_core_with(Kept {
        links: vec![link(7, "Steve")],
        ..knows_steve()
    })
}

pub(crate) fn command_of(user: u64, name: &str, arguments: &[&str]) -> Event {
    let mut event = slash(name, user, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = arguments.iter().map(|&argument| argument.into()).collect();
    }
    event
}

fn message_of(user: u64) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        user: NonZeroU64::new(user).unwrap(),
        ..message("!level Alex")
    }))
}

fn press_of(user: u64) -> Event {
    let Event::Press(event) = press("link-code", "b1") else {
        unreachable!();
    };
    Event::Press(Press {
        user: NonZeroU64::new(user).unwrap(),
        ..event
    })
}

#[test]
fn a_linked_member_is_named_for_a_message_a_slash_command_and_a_press() {
    for (event, player) in [
        (message_of(7), steve()),
        (message_of(8), None),
        (slash("online", 7, "t1"), steve()),
        (slash("online", 8, "t1"), None),
        (press_of(7), steve()),
        (press_of(8), None),
    ] {
        let (mut core, now) = linked_core();
        let label = format!("{event:?}");
        assert_eq!(noted(&mut core, event, now), player, "{label}");
    }
}

#[test]
fn only_what_a_linked_member_sends_names_the_player() {
    let (mut core, now) = linked_core();
    let joined = Event::JoinedServer {
        server: SERVER,
        member: NonZeroU64::new(7).unwrap(),
        username: "steve".into(),
        bot: false,
    };
    for (event, player) in [
        (message_of(7), steve()),
        (typing("level", "player", "St"), None),
        (joined, None),
        (Event::Tick, None),
    ] {
        let label = format!("{event:?}");
        assert_eq!(noted(&mut core, event, now), player, "{label}");
    }
}

#[test]
fn an_unlink_names_the_player_of_the_link_that_it_removes() {
    let (mut core, now) = linked_core();
    let (actions, note) = core.handle_traced(unlink_slash(7, "", &[]), now);
    assert!(
        actions.contains(&Action::Save(Part::Links(Vec::new()))),
        "{actions:?}"
    );
    assert_eq!(note.player, steve());
    assert_eq!(noted(&mut core, slash("online", 7, "t1"), now), None);
}

#[test]
fn a_link_whose_player_has_no_known_name_gives_only_the_uuid() {
    let (mut core, now) = ready_core_with(Kept {
        links: vec![link(7, "Steve")],
        ..Kept::default()
    });
    let only_uuid = NamedPlayer {
        uuid: Some(STEVE),
        name: None,
    };
    let player = noted(&mut core, slash("online", 7, "t1"), now);
    assert_eq!(player, Some(only_uuid));
}

#[test]
fn the_answer_to_a_lookup_of_one_name_names_its_player() {
    let (mut core, now) = linked_core();
    let asked = core.handle(discord("Alice", "!seen bob"), now);
    assert!(
        asked.contains(&Action::Fetch(Fetch::UuidOfName("bob".into()))),
        "{asked:?}"
    );
    assert_eq!(noted(&mut core, mojang("Bob"), now), named(BOB, "Bob"));
}

// Any member can type any word as a name.
#[test]
fn only_a_lookup_that_names_one_player_names_them_in_the_note() {
    let word = || Fetch::UuidOfName("banana".into());
    let failed = Event::Fetched(Fetched {
        fetch: word(),
        result: Err("the request timed out".into()),
    });
    let several = Fetch::UuidsOfNames(vec!["steve".into(), "bob".into()]);
    for (event, player) in [
        (fetched(word(), MOJANG_BOB), named(BOB, "Bob")),
        (no_player("banana"), None),
        (failed, None),
        (fetched_with_limit(word(), 500, MOJANG_BOB, None), None),
        (fetched(word(), "banana"), None),
        (
            fetched(several, &format!("[{MOJANG_STEVE},{MOJANG_BOB}]")),
            None,
        ),
        (fetched(Fetch::NameOfUuid(BOB), MOJANG_BOB), None),
    ] {
        let (mut core, now) = linked_core();
        core.handle(discord("Alice", "!seen banana"), now);
        let label = format!("{event:?}");
        assert_eq!(noted(&mut core, event, now), player, "{label}");
    }
}
