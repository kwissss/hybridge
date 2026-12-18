use super::auto_links::{MOJANG_POLARBLUNK, MOJANG_STEVE, POLARBLUNK, STEVE, link};
use super::join_requests::{
    HYPIXEL_POLARBLUNK, JOINED, NOT_BANNED, NOT_LINKED, REQUEST, polarblunk_request, request_post,
};
use super::moderation::OFFICER;
use super::*;

fn auto_accept(min_level: u16) -> (Settings, Kept) {
    (
        Settings {
            auto_accept: true,
            min_level,
            ..settings()
        },
        Kept {
            links: vec![link(8, "Steve"), link(9, "PolarBlunk")],
            ..Kept::default()
        },
    )
}

pub(super) fn accept_audit(player: &str, reason: &str, reply: &str, color: u32) -> Action {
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

// The bans and the links go by UUID, so Steve's request waits for Mojang.
fn steve_requests(core: &mut Core, now: Instant) -> Vec<Action> {
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    let mojang = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    without_saves(core.handle(mojang, now))
}

#[test]
fn auto_accept_takes_a_linked_player_and_writes_an_audit_entry() {
    let (mut core, now) = connected_core_with(auto_accept(0));
    core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
    assert_eq!(
        steve_requests(&mut core, now),
        [Action::SendInGame("g accept Steve".into())]
    );
    assert_eq!(
        core.handle(line(JOINED), now),
        [
            accept_audit("Steve", "Linked to <@8>, and not banned.", JOINED, GREEN),
            Action::Save(Part::JoinDates(vec![JoinDate {
                uuid: STEVE.into(),
                joined: wall(2),
                celebrated: None,
            }])),
            known(steve_joined(), STEVE),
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
            vec![known(
                request_post("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
                STEVE,
            )],
        ),
        (
            "no link",
            true,
            vec![],
            vec![known(
                request_post("Steve", &[NOT_LINKED, NOT_BANNED], no_link, true),
                STEVE,
            )],
        ),
        (
            "linked",
            true,
            vec![link(8, "Steve")],
            vec![Action::SendInGame("g accept Steve".into())],
        ),
    ];
    for (label, on, links, expected) in cases {
        let (mut core, now) = connected_core_with((
            Settings {
                auto_accept: on,
                lookups: false,
                ..settings()
            },
            Kept {
                links,
                ..Kept::default()
            },
        ));
        assert_eq!(
            untagged(steve_requests(&mut core, now)),
            expected,
            "{label}"
        );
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
            vec![known(
                request_post(
                    "PolarBlunk",
                    &["🔗 Linked to <@9>.", NOT_BANNED, "📈 SkyBlock level 539."],
                    "Auto-accept did not take this player, because their SkyBlock level is 539, below the minimum of 540.",
                    true,
                ),
                POLARBLUNK,
            )],
        ),
    ];
    for (label, min_level, expected) in cases {
        let (mut core, now) = connected_core_with(auto_accept(min_level));
        assert_eq!(
            core.handle(polarblunk_request(), now),
            [Action::Fetch(Fetch::UuidOfName("polarblunk".into()))],
            "{label}"
        );
        assert_eq!(
            without_saves(core.handle(
                fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
                now
            )),
            [Action::Fetch(Fetch::Profiles(POLARBLUNK.into()))],
            "{label}"
        );
        let profiles = fetched(Fetch::Profiles(POLARBLUNK.into()), HYPIXEL_POLARBLUNK);
        assert_eq!(untagged(core.handle(profiles, now)), expected, "{label}");
    }
    let (mut core, now) = connected_core_with(auto_accept(500));
    core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
    core.handle(polarblunk_request(), now);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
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
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(100);
        (
            Settings {
                lookups: false,
                ..settings
            },
            kept,
        )
    });
    assert_eq!(
        untagged(steve_requests(&mut core, now)),
        [known(
            request_post(
                "Steve",
                &["🔗 Linked to <@8>.", NOT_BANNED],
                "Auto-accept did not take this player, because lookups are not configured, so Hybridge cannot check the SkyBlock level.",
                true
            ),
            STEVE
        )]
    );
    let (mut core, now) = connected_core_with(auto_accept(100));
    core.handle(line(REQUEST), now);
    let unknown = Event::Fetched(Fetched {
        fetch: Fetch::UuidOfName("steve".into()),
        result: Err("timed out".into()),
    });
    // Without the UUID, the link cannot be found either.
    assert_eq!(
        untagged(core.handle(unknown, now)),
        [request_post(
            "Steve",
            &[
                NOT_LINKED,
                NOT_BANNED,
                "📈 Hybridge could not check the SkyBlock level. The Mojang API is not available. Try again later.",
            ],
            "",
            true
        )]
    );
}

#[test]
fn auto_accept_never_takes_a_banned_player() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(0);
        (
            Settings {
                lookups: false,
                ..settings
            },
            Kept {
                bans: vec![ban_of(STEVE)],
                ..kept
            },
        )
    });
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    assert_eq!(
        untagged(without_saves(core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            now
        ))),
        [known(
            request_post(
                "Steve",
                &[
                    "🔗 Linked to <@8>.",
                    "⛔ Banned, so the request has no Accept button. Reason: griefing",
                ],
                "",
                false
            ),
            STEVE
        )]
    );
    let (mut core, now) = connected_core_with({
        let (settings, kept) = auto_accept(0);
        (
            settings,
            Kept {
                bans: vec![ban_of(POLARBLUNK)],
                ..kept
            },
        )
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            now
        )),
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
    steve_requests(&mut core, now);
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
