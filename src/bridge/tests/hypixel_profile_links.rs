use super::accounts::link_slash;
use super::auto_links::{directory_knows, link};
use super::link_members::{Guild, admin_opens, guild_core, press};
use super::members_page::fetches;
use super::*;

// Recorded from Hypixel's player endpoint on 2026-11-29, trimmed to the social media links.
const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");
pub(super) const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");

fn profile_link(username: &str) -> Event {
    let mut event = link_slash(7, "t1", &["PolarBlunk"]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.author.username = username.into();
    }
    event
}

// Member 7 runs /link PolarBlunk, whose UUID the bridge knows.
pub(super) fn link_asks(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(profile_link("alice"), now)
}

// Member 7 links PolarBlunk with the Hypixel profile.
pub(super) fn link_by_profile(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(profile_link("Kwis."), now);
    let named = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    core.handle(named, now);
    core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now)
}

#[test]
fn the_hypixel_profile_links_when_it_names_the_member() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(profile_link("Kwis."), now),
        [
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::UuidOfName("polarblunk".into())),
        ]
    );
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now),
        [
            Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Link", "You are linked to PolarBlunk.", GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "PolarBlunk")])),
            Action::LogPlayer(player_logs::linked(
                7,
                player_logs::named(POLARBLUNK, "PolarBlunk")
            )),
        ]
    );
}

#[test]
fn the_hypixel_profile_refuses_another_or_no_discord_account() {
    let none = r#"{"success":true,"player":{"socialMedia":{"links":{}}}}"#;
    let cases = [
        (
            HYPIXEL_PLAYER,
            "PolarBlunk's Hypixel profile names another Discord account. Hybridge can read the profile again <t:1700010802:R>. Guild members can run /link without a name to link with a code now.",
        ),
        (
            none,
            "PolarBlunk's Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media. Hybridge can read the profile again <t:1700010802:R>. Guild members can run /link without a name to link with a code now.",
        ),
    ];
    for (body, text) in cases {
        let (mut core, now) = ready_core();
        core.handle(profile_link("alice"), now);
        core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now,
        );
        assert_eq!(
            core.handle(fetched(Fetch::Player(POLARBLUNK), body), now),
            [Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Link", text, RED)
            }],
            "{text}"
        );
    }
    let (mut core, now) = connected_core_with(settings().with_lookups(false));
    let actions = core.handle(profile_link("kwis."), now);
    assert!(
        matches!(actions.as_slice(), [Action::Respond { response: Response::Card(card) | Response::PrivateCard(card), .. }] if card_text(card).starts_with("Linking by Hypixel profile needs a Hypixel API key.")),
        "{actions:?}"
    );
}

fn polarblunk_known() -> (Core, Instant) {
    ready_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    })
}

fn refused_text(actions: Vec<Action>) -> String {
    let actions = without_saves(actions);
    match actions.as_slice() {
        [.., Action::EditResponse { card, .. }] => card_text(card),
        actions => panic!("{actions:?}"),
    }
}

#[test]
fn the_discord_name_of_a_profile_counts_for_three_hours() {
    for (body, text) in [
        (
            r#"{"success":true,"player":{"socialMedia":{"links":{"DISCORD":"bob"}}}}"#,
            "names another Discord account",
        ),
        (
            r#"{"success":true,"player":{}}"#,
            "names no Discord account",
        ),
        (
            r#"{"success":true,"player":null}"#,
            "names no Discord account",
        ),
    ] {
        let (mut core, now) = polarblunk_known();
        let at = |seconds| now + Duration::from_secs(seconds);
        assert_eq!(fetches(&link_asks(&mut core, now)), [&PLAYER], "{body}");
        let first = refused_text(core.handle(fetched(PLAYER, body), now));
        assert!(first.contains(text), "{body}: {first}");
        // The kept answer names the same time below, because it counts from the read.
        assert!(first.contains("<t:1700010802:R>"), "{body}: {first}");
        let again = link_asks(&mut core, at(10_799));
        assert_eq!(fetches(&again), [] as [&Fetch; 0], "{body}");
        assert_eq!(refused_text(again), first, "{body}");
        let expired = link_asks(&mut core, at(10_800));
        assert_eq!(fetches(&expired), [&PLAYER], "{body}");
    }
}

#[test]
fn a_link_after_a_failed_read_asks_again() {
    for body in [
        r#"{"success":false,"cause":"Something went wrong"}"#,
        r#"{"player":null}"#,
        "not json",
    ] {
        let (mut core, now) = polarblunk_known();
        link_asks(&mut core, now);
        let failed = refused_text(core.handle(fetched(PLAYER, body), now));
        assert!(
            failed.ends_with("The Hypixel API is not available. Try again later."),
            "{body}: {failed}"
        );
        let later = now + Duration::from_secs(60);
        assert_eq!(fetches(&link_asks(&mut core, later)), [&PLAYER], "{body}");
    }
}

// Otherwise it would show an old logout.
#[test]
fn seen_reads_the_player_again_after_a_link_and_after_another_seen() {
    const STATUS: Fetch = Fetch::OnlineStatus(POLARBLUNK);
    let logged_out = |at: u64| format!(r#"{{"success":true,"player":{{"lastLogout":{at}}}}}"#);
    let (mut core, now) = polarblunk_known();
    link_asks(&mut core, now);
    core.handle(fetched(PLAYER, &logged_out(1_699_919_353_000)), now);
    for (hours, at) in [(2, 1_700_000_100_000), (4, 1_700_010_000_000)] {
        let now = now + Duration::from_secs(hours * 3600);
        let asked = core.handle(discord("Alice", "!seen PolarBlunk"), now);
        assert_eq!(fetches(&asked), [&STATUS], "{hours}");
        let offline = r#"{"success":true,"session":{"online":false}}"#;
        let offline = core.handle(fetched(STATUS, offline), now);
        assert_eq!(fetches(&offline), [&PLAYER], "{hours}");
        core.handle(fetched(PLAYER, &logged_out(at)), now);
    }
    // The answers of !seen are not kept for /link either, because its own is over.
    let link = link_asks(&mut core, now + Duration::from_secs(4 * 3600 + 60));
    assert_eq!(fetches(&link), [&PLAYER]);
}

// The time counts from the read, not from the pick that took the kept answer.
#[test]
fn link_members_takes_the_answer_of_a_link_until_it_is_three_hours_old() {
    let (mut core, now) = guild_core(&Guild {
        players: &["PolarBlunk"],
        profiles: &[],
        server: vec![],
        roles: vec![],
    });
    let at = |seconds| now + Duration::from_secs(seconds);
    link_asks(&mut core, now);
    core.handle(fetched(PLAYER, r#"{"success":true,"player":{}}"#), now);
    for (seconds, reads) in [(7200, 0), (10_799, 0), (10_800, 1)] {
        admin_opens(&mut core, at(seconds));
        let picked = press(&mut core, "pick", &[POLARBLUNK.as_str()], at(seconds));
        assert_eq!(fetches(&picked), vec![&PLAYER; reads], "{seconds}");
    }
}
