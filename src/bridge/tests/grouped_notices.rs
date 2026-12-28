use super::auto_links::{MOJANG_STEVE, directory_knows};
use super::head_emojis::{head, listed, uploaded};
use super::*;

const BLANK: &str = "<:blank:950>\u{2002}";
const MINUTE: Duration = Duration::from_secs(60);

// The default settings group the login notices. The app has the blank mark and Alex's head, and
// the player directory knows Steve and Alex. The core is ready 2 seconds after the wall clock.
pub(super) fn grouped_core() -> (Core, Instant) {
    grouped_core_with(settings())
}

fn grouped_core_with(settings: Settings) -> (Core, Instant) {
    let seen = seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
    ]);
    let (mut core, now) = ready_core_with((settings, seen));
    core.handle(listed(&[(ALEX.as_str(), 78)]), now);
    let blank = Event::MarkUploaded {
        mark: Mark::Blank,
        emoji: NonZeroU64::new(950),
    };
    core.handle(blank, now);
    (core, now)
}

fn message_in(channel: NonZeroU64, id: u64) -> MessageRef {
    MessageRef {
        channel,
        message: NonZeroU64::new(id).unwrap(),
    }
}

fn message_id(id: u64) -> MessageRef {
    message_in(GUILD_CHANNEL, id)
}

fn group(lines: &[String]) -> Card {
    Card {
        color: None,
        sections: vec![lines.join("\n")],
        ..notification("", GREEN)
    }
}

// A line at this many seconds after the wall clock of settings().
fn row(seconds: u64, head: &str, text: &str) -> String {
    let time = 1_700_000_000 + seconds;
    format!("-# <t:{time}:t>\u{2002}{head}{text}")
}

fn alex_head() -> String {
    head(ALEX, 78)
}

fn new_group(lines: &[String]) -> Action {
    untagged_post(Post::Card {
        channel: GUILD_CHANNEL,
        card: group(lines),
    })
}

fn edit(id: u64, lines: &[String]) -> Action {
    Action::EditMessage {
        message: message_id(id),
        card: group(lines),
        enabled: true,
        pings: Vec::new(),
    }
}

// The posts and the edits, without the uploads of heads.
fn shown(actions: Vec<Action>) -> Vec<Action> {
    untagged(without_last_seen(actions))
        .into_iter()
        .filter(|action| !matches!(action, Action::UploadHeadEmoji { .. }))
        .collect()
}

fn handle(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    shown(core.handle(event, now))
}

pub(super) fn alex_joins() -> Event {
    line("Guild > Alex joined.")
}

pub(super) fn alex_leaves() -> Event {
    line("Guild > Alex left.")
}

// Alex's login starts a group, which Discord names 2001.
fn core_with_group() -> (Core, Instant) {
    core_with_group_in(GUILD_CHANNEL, settings())
}

fn core_with_group_in(channel: NonZeroU64, settings: Settings) -> (Core, Instant) {
    let (mut core, now) = grouped_core_with(settings);
    let login = core.handle(alex_joins(), now);
    let named = posted(&login, Some(message_in(channel, 2001)));
    assert_eq!(core.handle(named, now), []);
    (core, now)
}

// Whether the next notice starts a new post or goes into the group.
fn starts_a_new_post(core: &mut Core, now: Instant) -> bool {
    match &handle(core, alex_leaves(), now)[..] {
        [Action::Post { .. }] => true,
        [Action::EditMessage { .. }] => false,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_notice_goes_into_the_group_by_an_edit() {
    let (mut core, now) = grouped_core();
    let login = core.handle(alex_joins(), now);
    let named = posted(&login, Some(message_id(2001)));
    let alex = row(2, &alex_head(), "**Alex** joined.");
    assert_eq!(shown(login), [new_group(std::slice::from_ref(&alex))]);
    assert_eq!(core.handle(named, now), []);
    let steve = line("Guild > Steve left.");
    assert_eq!(
        handle(&mut core, steve, now + MINUTE),
        [edit(2001, &[alex, row(62, BLANK, "**Steve** left.")])]
    );
}

#[test]
fn a_member_has_one_line_at_the_bottom() {
    let (mut core, now) = core_with_group();
    core.handle(line("Guild > Steve joined."), now);
    assert_eq!(
        handle(&mut core, alex_leaves(), now + MINUTE),
        [edit(
            2001,
            &[
                row(2, BLANK, "**Steve** joined."),
                row(62, &alex_head(), "**Alex** left."),
            ]
        )]
    );
}

#[test]
fn a_notice_before_discord_names_the_message_goes_in_by_an_edit_then() {
    let (mut core, now) = grouped_core();
    let login = core.handle(alex_joins(), now);
    assert_eq!(handle(&mut core, alex_leaves(), now + MINUTE), []);
    assert_eq!(
        core.handle(posted(&login, Some(message_id(2001))), now + MINUTE),
        [edit(2001, &[row(62, &alex_head(), "**Alex** left.")])]
    );
}

#[test]
fn a_group_that_discord_refused_starts_again() {
    let (mut core, now) = grouped_core();
    let login = core.handle(alex_joins(), now);
    core.handle(posted(&login, None), now);
    assert!(starts_a_new_post(&mut core, now));
}

#[test]
fn any_other_message_in_the_channel_ends_the_group() {
    let bot = Event::DiscordMessage(Box::new(DiscordMessage {
        id: message_id(2002).message,
        author: DiscordUser {
            bot: true,
            ..user("Other bot")
        },
        ..message("hi")
    }));
    let cases = [
        ("a relayed chat line", line("Guild > Steve: hi"), true),
        (
            "a guild notification",
            line("[VIP] Steve joined the guild!"),
            true,
        ),
        ("a person's message", discord_with_id(2002, "hi"), true),
        ("another bot's message", bot, true),
        (
            "the answer to a slash command",
            Event::OtherMessage(message_id(2002)),
            true,
        ),
        (
            "Discord sends the group's own message",
            Event::OtherMessage(message_id(2001)),
            false,
        ),
        (
            "an older message comes late",
            Event::OtherMessage(message_id(2000)),
            false,
        ),
        (
            "a message in another channel",
            Event::OtherMessage(message_in(OTHER_CHANNEL, 2002)),
            false,
        ),
        ("a tick", Event::Tick, false),
    ];
    for (name, event, ends) in cases {
        let (mut core, now) = core_with_group();
        core.handle(event, now);
        assert_eq!(starts_a_new_post(&mut core, now), ends, "{name}");
    }
}

#[test]
fn a_notification_channel_of_its_own_keeps_its_group_through_guild_chat() {
    let own = settings().with_notification_channel(Some(OTHER_CHANNEL));
    let (mut core, now) = core_with_group_in(OTHER_CHANNEL, own.clone());
    core.handle(line("Guild > Steve: hi"), now);
    core.handle(discord_with_id(2002, "hi"), now);
    assert!(!starts_a_new_post(&mut core, now));
    let (mut core, now) = core_with_group_in(OTHER_CHANNEL, own);
    core.handle(Event::OtherMessage(message_in(OTHER_CHANNEL, 2002)), now);
    assert!(starts_a_new_post(&mut core, now));
}

#[test]
fn a_message_that_comes_before_discord_names_the_group_ends_it_when_it_is_newer() {
    for (other, ends) in [(2002, true), (2000, false)] {
        let (mut core, now) = grouped_core();
        let login = core.handle(alex_joins(), now);
        core.handle(discord_with_id(other, "hi"), now);
        core.handle(posted(&login, Some(message_id(2001))), now);
        assert_eq!(starts_a_new_post(&mut core, now), ends, "{other}");
    }
}

// The chat line waits for the UUID of an unknown author, and still comes after the group.
#[test]
fn a_chat_line_that_waits_for_its_head_ends_the_group() {
    let (mut core, now) =
        core_with_group_in(GUILD_CHANNEL, settings().with_card_head(HeadSize::Small));
    assert_eq!(
        without_last_seen(core.handle(line("Guild > Bob: hi"), now)),
        []
    );
    assert_eq!(handle(&mut core, alex_leaves(), now), []);
    let later = handle(&mut core, no_player("bob"), now);
    assert!(
        matches!(&later[..], [Action::PostChat(_), Action::Post { .. }]),
        "{later:?}"
    );
}

#[test]
fn a_group_takes_notices_for_an_hour() {
    let (mut core, now) = core_with_group();
    assert!(!starts_a_new_post(
        &mut core,
        now + 60 * MINUTE - Duration::from_secs(1)
    ));
    let (mut core, now) = core_with_group();
    assert!(starts_a_new_post(&mut core, now + 60 * MINUTE));
}

#[test]
fn the_21st_member_starts_a_new_post() {
    let names: Vec<String> = (1..=21).map(|n| format!("Member{n}")).collect();
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&known),
        ..Kept::default()
    });
    let joins = |name: &str| line(&format!("Guild > {name} joined."));
    let login = core.handle(joins(&names[0]), now);
    core.handle(posted(&login, Some(message_id(2001))), now);
    for name in &names[1..20] {
        let actions = handle(&mut core, joins(name), now);
        assert!(
            matches!(&actions[..], [Action::EditMessage { .. }]),
            "{actions:?}"
        );
    }
    let again = handle(&mut core, joins(&names[0]), now);
    assert!(
        matches!(&again[..], [Action::EditMessage { .. }]),
        "{again:?}"
    );
    assert_eq!(
        handle(&mut core, joins(&names[20]), now),
        [new_group(&[row(2, "", "**Member21** joined.")])]
    );
}

#[test]
fn a_deleted_group_and_a_restart_start_a_new_post() {
    let (mut core, now) = core_with_group();
    core.handle(Event::MessagesDeleted(vec![message_id(2001).message]), now);
    assert!(starts_a_new_post(&mut core, now));
    let (mut restarted, now) = grouped_core();
    assert!(starts_a_new_post(&mut restarted, now));
}

// Discord does not send again what the bridge missed when it starts a new session.
#[test]
fn a_lost_gateway_connection_ends_the_group() {
    for event in [
        Event::Disconnected(Side::Discord),
        Event::Connected(Side::Discord),
    ] {
        let (mut core, now) = core_with_group();
        let name = format!("{event:?}");
        core.handle(event, now);
        assert!(starts_a_new_post(&mut core, now), "{name}");
    }
}

// Discord sends no event for a message in a channel that the bot cannot view, or after it removed
// the bot from the server.
#[test]
fn a_lost_access_to_the_channel_ends_the_group() {
    let access = |channel, can_post| {
        bot_access(BotAccess {
            channels: [(channel, can_post)].into(),
            ..BotAccess::default()
        })
    };
    let cases = [
        ("the group's channel", access(GUILD_CHANNEL, false), true),
        ("another channel", access(OTHER_CHANNEL, false), false),
        ("the server", Event::RemovedFromServer(SERVER), true),
    ];
    for (name, lost, ends) in cases {
        let (mut core, now) = core_with_group();
        core.handle(access(GUILD_CHANNEL, true), now);
        core.handle(lost, now);
        core.handle(access(GUILD_CHANNEL, true), now);
        assert_eq!(starts_a_new_post(&mut core, now), ends, "{name}");
    }
}

#[test]
fn a_player_whom_mojang_cannot_name_keeps_each_line_with_the_blank_mark() {
    let (mut core, now) = core_with_group();
    let alex = row(2, &alex_head(), "**Alex** joined.");
    let joined = row(2, BLANK, "**Bob** joined.");
    let bob = |event: &str| line(&format!("Guild > Bob {event}"));
    assert_eq!(
        handle(&mut core, bob("joined."), now),
        [edit(2001, &[alex.clone(), joined.clone()])]
    );
    assert_eq!(handle(&mut core, no_player("bob"), now), []);
    let later = now + MINUTE;
    assert_eq!(
        handle(&mut core, bob("left."), later),
        [edit(2001, &[alex, joined, row(62, BLANK, "**Bob** left.")])]
    );
    assert_eq!(handle(&mut core, no_player("bob"), later), []);
}

// Mojang names Steve only after both of his notices.
#[test]
fn a_player_whom_mojang_names_late_gets_one_line_with_the_head() {
    let (mut core, now) = ready_core_with(settings());
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    let login = core.handle(line("Guild > Steve joined."), now);
    core.handle(posted(&login, Some(message_id(2001))), now);
    core.handle(line("Guild > Steve left."), now);
    let found = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    let edits = handle(&mut core, found, now);
    assert_eq!(
        edits.last(),
        Some(&edit(2001, &[row(2, &head(STEVE, 77), "**Steve** left.")]))
    );
}

#[test]
fn a_head_that_arrives_after_a_second_notice_changes_only_its_own_line() {
    let (mut core, now) = grouped_core();
    let login = core.handle(line("Guild > Steve joined."), now);
    core.handle(posted(&login, Some(message_id(2001))), now);
    let alex = row(62, &alex_head(), "**Alex** joined.");
    assert_eq!(
        handle(&mut core, alex_joins(), now + MINUTE),
        [edit(
            2001,
            &[row(2, BLANK, "**Steve** joined."), alex.clone()]
        )]
    );
    assert_eq!(
        without_saves(core.handle(uploaded(STEVE, Some(5001)), now + MINUTE)),
        [edit(
            2001,
            &[row(2, &head(STEVE, 5001), "**Steve** joined."), alex]
        )]
    );
}

#[test]
fn a_head_goes_into_a_group_that_ended() {
    let (mut core, now) = grouped_core();
    let login = core.handle(line("Guild > Steve joined."), now);
    core.handle(posted(&login, Some(message_id(2001))), now);
    core.handle(discord_with_id(2002, "hi"), now);
    core.handle(alex_joins(), now);
    assert_eq!(
        without_saves(core.handle(uploaded(STEVE, Some(5001)), now)),
        [edit(
            2001,
            &[row(2, &head(STEVE, 5001), "**Steve** joined.")]
        )]
    );
}
