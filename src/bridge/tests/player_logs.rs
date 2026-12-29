// The log lines that name a player: the joins, the leaves, and the kicks, the links, and the new
// names of guild members.
use super::accounts::{forcelink, unlink_slash};
use super::player_links::{directory_knows, link, mojang};
use super::*;

const JOINED: &str = "[VIP] Steve joined the guild!";
const LEFT: &str = "[VIP] Steve left the guild!";
const KICKED: &str = "[VIP] Steve was kicked from the guild by [MVP+] Alex!";

pub(super) fn named(uuid: PlayerUuid, name: &str) -> NamedPlayer {
    NamedPlayer {
        uuid: Some(uuid),
        name: Some(name.into()),
    }
}

pub(super) fn steve() -> NamedPlayer {
    named(STEVE, "Steve")
}

fn only_the_name(name: &str) -> NamedPlayer {
    NamedPlayer {
        uuid: None,
        name: Some(name.into()),
    }
}

pub(super) fn linked(discord: u64, player: NamedPlayer) -> PlayerLog {
    PlayerLog::Linked {
        discord: NonZeroU64::new(discord).unwrap(),
        player,
    }
}

pub(super) fn unlinked(discord: u64, player: NamedPlayer) -> PlayerLog {
    PlayerLog::Unlinked {
        discord: NonZeroU64::new(discord).unwrap(),
        player,
    }
}

fn logs(actions: Vec<Action>) -> Vec<PlayerLog> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::LogPlayer(log) => Some(log),
            _ => None,
        })
        .collect()
}

// The core knows Steve and Alex, and these links.
fn core_with_links(links: Vec<Link>) -> (Core, Instant) {
    connected_core_with(Kept {
        links,
        player_names: directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    })
}

type Logged = fn(NamedPlayer) -> PlayerLog;

const MOVES: [(&str, Logged); 3] = [
    (JOINED, PlayerLog::JoinedGuild),
    (LEFT, PlayerLog::LeftGuild),
    (KICKED, PlayerLog::Kicked),
];

#[test]
fn a_join_a_leave_and_a_kick_log_the_player_once_the_lookup_ends() {
    for (text, log) in MOVES {
        let (mut core, now) = ready_core();
        assert_eq!(logs(core.handle(line(text), now)), [], "{text}");
        let found = core.handle(mojang("Steve"), now);
        assert_eq!(logs(found), [log(steve())], "{text}");
    }
}

#[test]
fn a_join_a_leave_and_a_kick_whose_lookup_fails_log_only_the_name() {
    let failed = || {
        Event::Fetched(Fetched {
            fetch: Fetch::UuidOfName("steve".into()),
            result: Err("the request timed out".into()),
        })
    };
    for (text, log) in MOVES {
        for answer in [no_player("steve"), failed()] {
            let (mut core, now) = ready_core();
            core.handle(line(text), now);
            let logged = logs(core.handle(answer, now));
            assert_eq!(logged, [log(only_the_name("Steve"))], "{text}");
        }
    }
}

#[test]
fn only_a_line_about_a_join_or_a_leave_logs_the_player() {
    let stays = [
        "Guild > [VIP] Steve [Member]: hi",
        "Guild > Steve joined.",
        "Guild > Steve left.",
        "[VIP] Steve was promoted from Member to Officer",
        "[MVP+] Alex has muted [VIP] Steve for 1h",
        // The first word is no name.
        "Hello, Steve left the guild!",
    ];
    let mut cases = vec![(LEFT, vec![PlayerLog::LeftGuild(steve())])];
    cases.extend(stays.map(|text| (text, vec![])));
    for (text, logged) in cases {
        let (mut core, now) = core_with_links(vec![link(7, "Steve")]);
        assert_eq!(logs(core.handle(line(text), now)), logged, "{text}");
    }
}

#[test]
fn a_new_link_logs_the_player_and_the_discord_user() {
    let (mut core, now) = core_with_links(Vec::new());
    let actions = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "steve"), now);
    assert_eq!(logs(actions), [linked(7, steve())]);
}

#[test]
fn a_link_logs_each_link_that_it_replaces_as_removed() {
    let (mut core, now) = core_with_links(vec![link(7, "Alex"), link(8, "Steve")]);
    let actions = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    assert_eq!(
        logs(actions),
        [
            unlinked(7, named(ALEX, "Alex")),
            unlinked(8, steve()),
            linked(7, steve()),
        ]
    );
}

#[test]
fn a_link_that_is_made_again_without_a_change_logs_nothing() {
    let (mut core, now) = core_with_links(vec![link(7, "Steve")]);
    let actions = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    assert!(
        actions.contains(&Action::Save(Part::Links(vec![link(7, "Steve")]))),
        "{actions:?}"
    );
    assert_eq!(logs(actions), []);
}

#[test]
fn a_removed_link_logs_the_player_and_the_discord_user() {
    let (mut core, now) = core_with_links(vec![link(7, "Steve")]);
    let actions = core.handle(unlink_slash(7, "", &[]), now);
    assert_eq!(logs(actions), [unlinked(7, steve())]);
}

#[test]
fn a_removed_link_whose_player_has_no_known_name_logs_only_the_uuid() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve")],
        ..Kept::default()
    });
    let actions = core.handle(unlink_slash(7, "", &[]), now);
    let only_uuid = NamedPlayer {
        uuid: Some(STEVE),
        name: None,
    };
    assert_eq!(logs(actions), [unlinked(7, only_uuid)]);
}

// Any member can type any word as a name.
#[test]
fn only_a_command_about_a_player_logs_one() {
    for (event, logged) in [
        (
            unlink_slash(3, "Steve", &[ADMIN_ROLE]),
            vec![unlinked(7, steve())],
        ),
        (forcelink(3, &[ADMIN_ROLE], "7", "banana"), vec![]),
        (unlink_slash(3, "banana", &[ADMIN_ROLE]), vec![]),
    ] {
        let (mut core, now) = core_with_links(vec![link(7, "Steve")]);
        let mut actions = core.handle(event, now);
        actions.extend(core.handle(no_player("banana"), now));
        assert_eq!(logs(actions), logged);
    }
}

#[test]
fn a_new_name_of_a_guild_member_logs_both_names_with_and_without_a_link() {
    for links in [Vec::new(), vec![link(7, "Steve")]] {
        let (mut core, now) = ready_core_with(Kept {
            links,
            ..seen_members(&[(STEVE, "OldSteve", 1_690_000_000)])
        });
        core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
        let actions = core.handle(mojang("Steve"), now);
        let card = (actions.iter())
            .position(|action| matches!(action, Action::PostCard { .. }))
            .expect("the notice of the new name");
        let log = (actions.iter()).position(|action| matches!(action, Action::LogPlayer(_)));
        assert!(log > Some(card), "{actions:?}");
        let renamed = PlayerLog::Renamed {
            uuid: STEVE,
            old: "OldSteve".into(),
            new: "Steve".into(),
        };
        assert_eq!(logs(actions), [renamed]);
    }
}
