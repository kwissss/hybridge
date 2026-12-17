use super::auto_links::{MOJANG_POLARBLUNK, MOJANG_STEVE, POLARBLUNK, STEVE, link};
use super::join_requests::{JOINED, REQUEST};
use super::moderation::OFFICER;
use super::*;

// Recorded from the Hypixel API on 2026-11-29: PolarBlunk's selected profile has 53923
// experience, so SkyBlock level 539.
const HYPIXEL_POLARBLUNK: &str = include_str!("fixtures/hypixel_polarblunk.json");

fn auto_accept(min_level: u16) -> Settings {
    Settings {
        auto_accept: true,
        min_level,
        links: vec![link(8, "Steve"), link(9, "PolarBlunk")],
        ..settings()
    }
}

pub(super) fn card(player: &str, note: &str, accept: bool) -> Action {
    Action::PostButtons {
        channel: OFFICER_CHANNEL,
        embed: Embed {
            author: Some(format!("{player} wants to join the guild")),
            icon_url: Some(format!("https://mc-heads.net/avatar/{player}")),
            color: YELLOW,
            description: note.into(),
            fields: Vec::new(),
        },
        buttons: if accept {
            vec![Button {
                id: format!("join-accept:{player}"),
                label: "Accept",
                danger: false,
            }]
        } else {
            vec![]
        },
    }
}

fn accept_audit(player: &str, reason: &str, reply: &str, color: u32) -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        embed: Embed {
            fields: vec![
                ("Player".into(), player.into()),
                ("Reason".into(), reason.into()),
                ("Reply".into(), reply.into()),
            ],
            ..answer("Auto-accept", "", color)
        },
    }
}

// From research of Hypixel's join request, not captured.
fn polarblunk_request() -> Event {
    line(&REQUEST.replace("[VIP] Steve", "[MVP+] PolarBlunk"))
}

#[test]
fn auto_accept_takes_a_linked_player_and_writes_an_audit_entry() {
    let (mut core, now) = connected_core_with(auto_accept(0));
    core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::SendInGame("g accept Steve".into())]
    );
    assert_eq!(
        core.handle(line(JOINED), now),
        [
            accept_audit("Steve", "Linked to <@8>, and not banned.", JOINED, GREEN),
            Action::Fetch(Fetch::Uuid("steve".into())),
            steve_joined(),
        ]
    );
}

#[test]
fn a_request_that_fails_a_check_goes_to_the_officers() {
    let no_link =
        "Auto-accept did not take this player, because they have no linked Discord account.";
    let cases = [
        (
            "auto-accept off",
            false,
            vec![],
            vec![card("Steve", "", true)],
        ),
        ("no link", true, vec![], vec![card("Steve", no_link, true)]),
        (
            "linked",
            true,
            vec![link(8, "steve")],
            vec![Action::SendInGame("g accept Steve".into())],
        ),
    ];
    for (label, on, links, expected) in cases {
        let (mut core, now) = connected_core_with(Settings {
            auto_accept: on,
            links,
            ..settings()
        });
        assert_eq!(core.handle(line(REQUEST), now), expected, "{label}");
    }
}

#[test]
fn the_minimum_skyblock_level_takes_one_lookup() {
    let cases = [
        (
            "level 539, at least 500",
            500,
            vec![Action::SendInGame("g accept PolarBlunk".into())],
        ),
        (
            "level 539, at least 540",
            540,
            vec![card(
                "PolarBlunk",
                "Auto-accept did not take this player, because their SkyBlock level is 539, below the minimum of 540.",
                true,
            )],
        ),
    ];
    for (label, min_level, expected) in cases {
        let (mut core, now) = connected_core_with(auto_accept(min_level));
        assert_eq!(
            core.handle(polarblunk_request(), now),
            [Action::Fetch(Fetch::Uuid("polarblunk".into()))],
            "{label}"
        );
        assert_eq!(
            core.handle(
                fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK),
                now
            ),
            [Action::Fetch(Fetch::Profiles(POLARBLUNK.into()))],
            "{label}"
        );
        let profiles = fetched(Fetch::Profiles(POLARBLUNK.into()), HYPIXEL_POLARBLUNK);
        assert_eq!(core.handle(profiles, now), expected, "{label}");
    }
    let (mut core, now) = connected_core_with(auto_accept(500));
    core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
    core.handle(polarblunk_request(), now);
    core.handle(
        fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(
        fetched(Fetch::Profiles(POLARBLUNK.into()), HYPIXEL_POLARBLUNK),
        now,
    );
    let joined = "[MVP+] PolarBlunk joined the guild!";
    assert_eq!(
        core.handle(line(joined), now)[0],
        accept_audit(
            "PolarBlunk",
            "Linked to <@9>, not banned, and SkyBlock level 539 of at least 500.",
            joined,
            GREEN
        )
    );
}

#[test]
fn a_level_that_cannot_be_checked_leaves_the_request_to_the_officers() {
    let (mut core, now) = connected_core_with(Settings {
        lookups: false,
        ..auto_accept(100)
    });
    assert_eq!(
        core.handle(line(REQUEST), now),
        [card(
            "Steve",
            "Auto-accept did not take this player, because lookups are not configured, so Hybridge cannot check the SkyBlock level.",
            true
        )]
    );
    let (mut core, now) = connected_core_with(auto_accept(100));
    core.handle(line(REQUEST), now);
    let unknown = Event::Fetched(Fetched {
        fetch: Fetch::Uuid("steve".into()),
        result: Err("timed out".into()),
    });
    assert_eq!(
        core.handle(unknown, now),
        [card(
            "Steve",
            "Auto-accept could not check the SkyBlock level. The Mojang API is not available. Try again later.",
            true
        )]
    );
}

#[test]
fn auto_accept_never_takes_a_banned_player() {
    let (mut core, now) = connected_core_with(Settings {
        bans: vec![ban_of(STEVE)],
        ..auto_accept(0)
    });
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::Uuid("steve".into()))]
    );
    assert_eq!(
        core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now),
        [card(
            "Steve",
            "This player is banned, so the request has no Accept button. Reason: griefing",
            false
        )]
    );
    let (mut core, now) = connected_core_with(Settings {
        bans: vec![ban_of(POLARBLUNK)],
        ..auto_accept(0)
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now),
        [Action::SendInGame("g accept Steve".into())],
        "another player's ban"
    );
}

fn ban_of(uuid: &str) -> Ban {
    Ban {
        uuid: uuid.into(),
        player: "Steve".into(),
        reason: "griefing".into(),
        officer: OFFICER,
        at: std::time::UNIX_EPOCH,
        until: None,
    }
}

#[test]
fn hypixels_refusal_of_an_auto_accept_goes_into_the_audit_entry() {
    let (mut core, now) = connected_core_with(auto_accept(0));
    core.handle(line(REQUEST), now);
    let full = "Your guild is full!";
    assert_eq!(
        core.handle(line(full), now),
        [accept_audit(
            "Steve",
            "Linked to <@8>, and not banned.",
            full,
            RED
        )]
    );
    core.handle(line(REQUEST), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(11)),
        [accept_audit(
            "Steve",
            "Linked to <@8>, and not banned.",
            "Hypixel did not answer.",
            YELLOW
        )]
    );
}
