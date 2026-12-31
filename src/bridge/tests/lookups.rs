use super::coleweight::{GOOD, coleweight, coleweight_on};
use super::members_page::fetches;
use super::rejected_keys::API_KEY_REFUSED;
use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The Hypixel profiles keep
// only the fields that the level reads, and only PolarBlunk's member profile.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
const MOJANG_UNKNOWN: &str = include_str!("fixtures/mojang_unknown.json");
pub(super) const HYPIXEL_POLARBLUNK: &str = include_str!("fixtures/hypixel_polarblunk.json");
pub(super) const HYPIXEL_NO_PROFILES: &str = include_str!("fixtures/hypixel_no_profiles.json");
const HYPIXEL_INVALID_KEY: &str = include_str!("fixtures/hypixel_invalid_key.json");

// PolarBlunk's selected profile, Apple, has 53923 experience.
pub(super) const POLARBLUNK_LEVEL: &str =
    "SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77";

// A message in the guild channel. Each user has a cooldown of their own.
pub(super) fn prefix_from(user: u64, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        user: NonZeroU64::new(user).unwrap(),
        ..message(content)
    }))
}

// The lines in the game, without the messages of Alice. Hypixel shows each line back at once.
pub(super) fn answers(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    (sends(shown_over_time(core, actions, now)).into_iter())
        .filter(
            |action| !matches!(action, Action::SendInGame(line) if line.starts_with("gc Alice: ")),
        )
        .collect()
}

pub(super) fn uuid(name: &str) -> Fetch {
    Fetch::UuidOfName(name.into())
}

pub(super) fn profiles(uuid: PlayerUuid) -> Fetch {
    Fetch::Profiles(uuid)
}

pub(super) fn answered(fetch: Fetch, status: u16, body: &str) -> Event {
    fetched_with_limit(fetch, status, body, None)
}

pub(super) fn deferred(token: &str) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: Response::Deferred { ephemeral: false },
    }
}

pub(super) fn edited(token: &str, card: Card) -> Action {
    Action::EditResponse {
        interaction: interaction(token),
        card,
    }
}

#[test]
fn level_resolves_the_name_then_reads_the_selected_profile() {
    let (mut core, now) = settled_core();
    let mut actions = core.handle(prefix_from(7, "!level polarblunk"), now);
    assert_eq!(fetches(&actions), [&uuid("polarblunk")]);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    assert_eq!(
        fetches(&actions),
        [&uuid("polarblunk"), &profiles(POLARBLUNK)]
    );
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: !level polarblunk"), gc(POLARBLUNK_LEVEL)]
    );
}

#[test]
fn game_level_replies_in_one_line_and_on_discord() {
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let actions = shown_back(&mut core, actions, now + Duration::from_secs(1));
    let (sent, posted): (Vec<Action>, Vec<Action>) = without_saves(actions)
        .into_iter()
        .filter(|action| {
            !matches!(
                action,
                Action::Fetch(_) | Action::LogKeyRequest(_) | Action::ReadPlayerHistory(_)
            )
        })
        .partition(|action| matches!(action, Action::SendInGame(_)));
    let reply =
        "SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77";
    assert_eq!(sent, [gc(reply)]);
    // Pridge's level rule, from formats_default.json of shrimple-guild/pridge at commit 480d447.
    let pridge_level = regex::Regex::new(
        r"^(.+) level for (.+) \((.+)\): (.+) \| Total XP: (.+) \| XP for level (.+): (.+)$",
    )
    .unwrap();
    assert!(pridge_level.is_match(reply));
    let shown = r"SkyBlock level for **PolarBlunk** (Apple): **539** \| Total XP: 53,923 \| XP for level 540: 77";
    assert_eq!(
        untagged(posted),
        [
            chat_post(
                GUILD_CHANNEL,
                said_card("Steve", GRAY, &["!level PolarBlunk"]),
                Chat::Guild,
                1
            ),
            line_card_to(GUILD_CHANNEL, said_card("TIDEWATERRRRRRRR", GRAY, &[shown])),
        ]
    );
}

#[test]
fn game_level_without_a_name_looks_up_the_caller() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !level"), now);
    assert!(
        actions.contains(&Action::Fetch(uuid("steve"))),
        "Expected a UUID fetch for steve."
    );
}

#[test]
fn lookups_without_an_api_key_reply_not_configured() {
    let (mut core, now) = connected_core_with((settings().with_lookups(false), knows_steve()));
    core.handle(Event::Connected(Side::Discord), now);
    let text = "Lookups need a Hypixel key. The person who hosts the bridge can set one.";
    assert_eq!(
        sends(core.handle(line("Guild > [VIP] Steve [Member]: !level"), now)),
        [gc(text)]
    );
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    let actions = core.handle(prefix_from(7, "!level PolarBlunk"), now);
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}

#[test]
fn lookup_failures_get_a_clear_reply() {
    let timeout = Event::Fetched(Fetched {
        fetch: profiles(POLARBLUNK),
        result: Err("operation timed out".into()),
    });
    let cases = [
        (
            "captured: unknown player",
            vec![answered(uuid("polarblunk"), 404, MOJANG_UNKNOWN)],
            "No player is named polarblunk.",
        ),
        (
            "Mojang outage",
            vec![answered(uuid("polarblunk"), 503, "")],
            "The Mojang API is not available. Try again later.",
        ),
        (
            "captured: player without SkyBlock",
            vec![
                answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK),
                answered(profiles(POLARBLUNK), 200, HYPIXEL_NO_PROFILES),
            ],
            "PolarBlunk has no SkyBlock profile.",
        ),
        (
            "Hypixel timeout",
            vec![
                answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK),
                timeout,
            ],
            "The Hypixel API is not available. Try again later.",
        ),
        (
            "Hypixel outage",
            vec![
                answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK),
                answered(profiles(POLARBLUNK), 502, "<html>Bad Gateway</html>"),
            ],
            "The Hypixel API is not available. Try again later.",
        ),
    ];
    for (name, events, text) in cases {
        let (mut core, now) = settled_core();
        let mut actions = core.handle(prefix_from(7, "!level polarblunk"), now);
        for event in events {
            actions.extend(core.handle(event, now));
        }
        assert_eq!(answers(&mut core, actions, now), [gc(text)], "{name}");
    }
}

#[test]
fn a_member_who_left_a_co_op_reads_the_remaining_profile() {
    // Hand-made: PolarBlunk's member profile on the selected Apple is deleted.
    let body = r#"{"success":true,"profiles":[
        {"cute_name":"Apple","selected":true,"members":{"02dc5178f7ec425484011a57a7442a2f":
            {"leveling":{"experience":900},"profile":{"deletion_notice":{"timestamp":1}}}}},
        {"cute_name":"Coconut","selected":false,"members":{"02dc5178f7ec425484011a57a7442a2f":
            {"leveling":{"experience":28567},"profile":{}}}}]}"#;
    let (mut core, now) = settled_core();
    let mut actions = core.handle(prefix_from(7, "!level polarblunk"), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, body), now));
    assert_eq!(
        answers(&mut core, actions, now),
        [gc(
            "SkyBlock level for PolarBlunk (Coconut): 285 | Total XP: 28,567 | XP for level 286: 33"
        )]
    );
}

#[test]
fn an_invalid_api_key_alerts_admins() {
    let (mut core, now) = settled_core();
    let mut actions = core.handle(prefix_from(7, "!level polarblunk"), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    let refused = core.handle(
        answered(profiles(POLARBLUNK), 403, HYPIXEL_INVALID_KEY),
        now,
    );
    assert_eq!(
        refused,
        [alert(
            AlertKind::ApiKeyRefused,
            "The Hypixel API refuses the API key, so lookups fail. Hypixel says: Invalid API key",
            RED
        )]
    );
    assert_eq!(answers(&mut core, actions, now), [gc(API_KEY_REFUSED)]);
}

#[test]
fn invalid_names_get_no_fetch() {
    let (mut core, now) = settled_core();
    let actions = core.handle(prefix_from(7, "!level bad/name"), now);
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    assert_eq!(
        answers(&mut core, actions, now),
        [gc("That is not a valid player name.")]
    );
}

// In a bridge channel, a slash command also shows in the game.
#[test]
fn a_slash_lookup_in_a_bridge_channel_also_answers_in_game() {
    let (mut core, now) = settled_core_with((coleweight_on(), knows_steve()));
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "coleweight", Some("Steve")), now);
    actions.extend(core.handle(answered(coleweight(STEVE), 200, GOOD), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: /coleweight Steve"),
            gc("Steve (Banana) has 728 coleweight (#17,745, top 13.33%)."),
        ]
    );

    let later = now + Duration::from_secs(20);
    let event = slash_in(GUILD_CHANNEL, "coleweight", Some("NoSuchPlayer123"));
    let mut actions = core.handle(event, later);
    actions.extend(core.handle(
        answered(uuid("nosuchplayer123"), 404, MOJANG_UNKNOWN),
        later,
    ));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            gc("Alice: /coleweight NoSuchPlayer123"),
            gc("No player is named NoSuchPlayer123."),
        ]
    );
}

#[test]
fn game_level_writes_large_numbers_with_thousands_separators() {
    // Hand-made: 5 XP into level 12345.
    let body = r#"{"success":true,"profiles":[
        {"cute_name":"Apple","selected":true,"members":{"02dc5178f7ec425484011a57a7442a2f":
            {"leveling":{"experience":1234505},"profile":{}}}}]}"#;
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, body), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc(
            "SkyBlock level for PolarBlunk (Apple): 12,345 | Total XP: 1,234,505 | XP for level 12,346: 95"
        )]
    );
}

#[test]
fn lookup_replies_censor_filtered_words() {
    let (mut core, now) = connected_core_with((
        coleweight_on().with_filtered_words(vec!["badword".into()]),
        knows_steve(),
    ));
    core.handle(Event::Connected(Side::Discord), now);
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !level Badword"), now);
    actions.extend(core.handle(answered(uuid("badword"), 404, MOJANG_UNKNOWN), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("No player is named [censored].")]
    );

    let later = now + Duration::from_secs(20);
    let mut actions = core.handle(
        slash_in(GUILD_CHANNEL, "coleweight", Some("Badword")),
        later,
    );
    actions.extend(core.handle(answered(uuid("badword"), 404, MOJANG_UNKNOWN), later));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            gc("Alice: /coleweight [censored]"),
            gc("No player is named [censored]."),
        ]
    );
}

// Links member 7 to PolarBlunk.
fn linked_to_polarblunk() -> Kept {
    Kept {
        links: vec![player_links::link(7, "PolarBlunk")],
        player_names: player_links::directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    }
}

#[test]
fn a_prefix_lookup_without_a_name_looks_up_the_linked_player() {
    let (mut core, now) = settled_core_with(linked_to_polarblunk());
    let mut actions = core.handle(prefix_from(7, "!level"), now);
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: !level"), gc(POLARBLUNK_LEVEL),]
    );
    for command in ["skills", "catacombs", "slayer"] {
        let (mut core, now) = settled_core_with(linked_to_polarblunk());
        assert_eq!(
            fetches(&core.handle(prefix_from(7, &format!("!{command}")), now)),
            [&profiles(POLARBLUNK)],
            "{command}"
        );
    }
}

#[test]
fn a_named_player_wins_over_the_linked_one() {
    let (mut core, now) = settled_core_with(linked_to_polarblunk());
    assert_eq!(
        fetches(&core.handle(prefix_from(7, "!level Steve"), now)),
        [&profiles(STEVE)]
    );
}

#[test]
fn a_lookup_without_a_name_or_a_link_says_to_name_a_player_or_link() {
    let text =
        "Name a player, for example !level PolarBlunk, or link your Minecraft account with /link.";
    let (mut core, now) = settled_core_with(linked_to_polarblunk());
    let actions = core.handle(prefix_from(9, "!level"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: !level"), gc(text)]
    );
}

// A key would not help a member who still has to name a player.
#[test]
fn a_lookup_without_a_name_a_link_or_an_api_key_says_to_name_a_player() {
    let start = (settings().with_lookups(false), linked_to_polarblunk());
    let (mut core, now) = settled_core_with(start);
    let text =
        "Name a player, for example !level PolarBlunk, or link your Minecraft account with /link.";
    let actions = core.handle(prefix_from(8, "!level"), now);
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}
