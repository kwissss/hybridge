use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The Hypixel profiles keep
// only the fields that the level reads, and only PolarBlunk's member profile.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
const MOJANG_UNKNOWN: &str = include_str!("fixtures/mojang_unknown.json");
pub(super) const HYPIXEL_POLARBLUNK: &str = include_str!("fixtures/hypixel_polarblunk.json");
pub(super) const HYPIXEL_NO_PROFILES: &str = include_str!("fixtures/hypixel_no_profiles.json");
const HYPIXEL_INVALID_KEY: &str = include_str!("fixtures/hypixel_invalid_key.json");

// Each token gets its own user, so the cooldown refuses no lookup.
pub(super) fn level_slash(player: &str, token: &str) -> Event {
    let user = token.bytes().map(u64::from).sum();
    Event::SlashCommand(SlashCommand {
        interaction: interaction(token),
        name: "level".into(),
        arguments: vec![player.into()],
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(user).unwrap(),
        author: super::user("Alice"),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    })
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

pub(super) fn fetches(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect()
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

pub(super) fn failed(text: &str) -> Card {
    answer("SkyBlock Level", text, RED)
}

// PolarBlunk's selected profile, Apple, has 53923 experience. The card shows the facts of
// the game line.
pub(super) fn polarblunk_level() -> Card {
    let facts = facts_section(&[
        ("SkyBlock Level", "539"),
        ("Total XP", "53,923"),
        ("XP for level 540", "77"),
        ("Profile", "Apple"),
    ]);
    Card {
        footnote: None,
        spaced: false,
        color: Some(GREEN),
        head: Some(CardHead::Thumbnail(POLARBLUNK)),
        waits: None,
        sections: vec!["**PolarBlunk**".into(), facts],
        buttons: Vec::new(),
    }
}

#[test]
fn slash_level_resolves_the_name_then_reads_the_selected_profile() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(level_slash("polarblunk", "t1"), now),
        [deferred("t1"), Action::Fetch(uuid("polarblunk"))]
    );
    assert_eq!(
        fetches(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now),
        [edited("t1", polarblunk_level())]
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
        .filter(|action| !matches!(action, Action::Fetch(_)))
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
        posted,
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
    let text = "Lookups need a Hypixel API key. Ask an admin to set one.";
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t1"), now),
        [reply("t1", failed(text), false)]
    );
    assert_eq!(
        sends(core.handle(line("Guild > [VIP] Steve [Member]: !level"), now)),
        [gc(text)]
    );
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
        let (mut core, now) = ready_core();
        core.handle(level_slash("polarblunk", "t1"), now);
        let actions: Vec<Action> = events
            .into_iter()
            .flat_map(|event| without_saves(core.handle(event, now)))
            .filter(|action| !matches!(action, Action::Fetch(_)))
            .collect();
        assert_eq!(actions, [edited("t1", failed(text))], "{name}");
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
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let actions = core.handle(answered(profiles(POLARBLUNK), 200, body), now);
    let [Action::EditResponse { card, .. }] = actions.as_slice() else {
        panic!("expected exactly one EditResponse action");
    };
    assert_eq!(
        facts_of(card),
        [
            ("SkyBlock Level".to_string(), "285".to_string()),
            ("Total XP".into(), "28,567".into()),
            ("XP for level 286".into(), "33".into()),
            ("Profile".into(), "Coconut".into()),
        ]
    );
}

#[test]
fn an_invalid_api_key_alerts_admins() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(
        core.handle(
            answered(profiles(POLARBLUNK), 403, HYPIXEL_INVALID_KEY),
            now
        ),
        [
            alert(
                AlertKind::ApiKeyRefused,
                "The Hypixel API refuses the API key, so lookups fail. Hypixel says: Invalid API key",
                RED
            ),
            edited(
                "t1",
                failed("The Hypixel API is not available. Try again later.")
            ),
        ]
    );
}

#[test]
fn invalid_names_get_no_fetch() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(level_slash("bad/name", "t1"), now),
        [
            deferred("t1"),
            edited("t1", failed("That is not a valid player name.")),
        ]
    );
}

#[test]
fn slash_level_in_a_bridge_channel_also_answers_in_game() {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "level", Some("PolarBlunk")), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: /level PolarBlunk"),
            gc(
                "SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77"
            ),
        ]
    );

    let later = now + Duration::from_secs(20);
    let mut actions = core.handle(
        slash_in(GUILD_CHANNEL, "level", Some("NoSuchPlayer123")),
        later,
    );
    actions.extend(core.handle(
        answered(uuid("nosuchplayer123"), 404, MOJANG_UNKNOWN),
        later,
    ));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            gc("Alice: /level NoSuchPlayer123"),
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
        settings().with_filtered_words(vec!["badword".into()]),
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
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "level", Some("Badword")), later);
    actions.extend(core.handle(answered(uuid("badword"), 404, MOJANG_UNKNOWN), later));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [
            gc("Alice: /level [censored]"),
            gc("No player is named [censored]."),
        ]
    );
}

// Links member 7, who sends slash_in, to PolarBlunk.
fn linked_to_polarblunk() -> Kept {
    Kept {
        links: vec![auto_links::link(7, "PolarBlunk")],
        player_names: auto_links::directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    }
}

fn prefix_from(user: u64, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        user: NonZeroU64::new(user).unwrap(),
        ..message(content)
    }))
}

#[test]
fn a_slash_lookup_without_a_name_looks_up_the_linked_player() {
    let (mut core, now) = ready_core_with(linked_to_polarblunk());
    assert_eq!(
        core.handle(slash_in(OTHER_CHANNEL, "level", Some("")), now),
        [deferred("t1"), Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now),
        [edited("t1", polarblunk_level())]
    );
    for command in ["skills", "catacombs", "slayer"] {
        let (mut core, now) = ready_core_with(linked_to_polarblunk());
        assert_eq!(
            core.handle(slash_in(OTHER_CHANNEL, command, Some("")), now),
            [deferred("t1"), Action::Fetch(profiles(POLARBLUNK))],
            "{command}"
        );
    }
}

#[test]
fn a_prefix_lookup_without_a_name_looks_up_the_linked_player() {
    let (mut core, now) = settled_core_with(linked_to_polarblunk());
    let mut actions = core.handle(prefix_from(7, "!level"), now);
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !level"),
            gc(
                "SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77"
            ),
        ]
    );
}

#[test]
fn a_named_player_wins_over_the_linked_one() {
    for event in [
        slash_in(GUILD_CHANNEL, "level", Some("Steve")),
        prefix_from(7, "!level Steve"),
    ] {
        let (mut core, now) = settled_core_with(linked_to_polarblunk());
        assert_eq!(
            fetches(core.handle(event, now)),
            [Action::Fetch(profiles(STEVE))]
        );
    }
}

#[test]
fn a_lookup_without_a_name_or_a_link_says_to_name_a_player_or_link() {
    let text =
        "Name a player, for example /level PolarBlunk, or link your Minecraft account with /link.";
    let (mut core, now) = settled_core_with(linked_to_polarblunk());
    let mut event = slash("level", 8, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![String::new()];
    }
    assert_eq!(core.handle(event, now), [reply("t1", failed(text), false)]);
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
    let mut event = slash("level", 8, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![String::new()];
    }
    let text =
        "Name a player, for example /level PolarBlunk, or link your Minecraft account with /link.";
    assert_eq!(core.handle(event, now), [reply("t1", failed(text), false)]);
}
