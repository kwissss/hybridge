use super::accounts::link_slash;
use super::auto_links::link;
use super::*;

// Recorded from Hypixel's player endpoint on 2026-11-29, trimmed to the social media links.
const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");
const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");

fn profile_link(username: &str) -> Event {
    let mut event = link_slash(7, "t1", &["PolarBlunk"]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.author.username = username.into();
    }
    event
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
            "PolarBlunk's Hypixel profile names another Discord account.",
        ),
        (
            none,
            "PolarBlunk's Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media, then try again.",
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
