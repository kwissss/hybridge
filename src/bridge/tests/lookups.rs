use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The Hypixel profiles keep
// only the fields that the level reads, and only PolarBlunk's member profile.
const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
const MOJANG_UNKNOWN: &str = include_str!("fixtures/mojang_unknown.json");
const HYPIXEL_POLARBLUNK: &str = include_str!("fixtures/hypixel_polarblunk.json");
const HYPIXEL_NO_PROFILES: &str = include_str!("fixtures/hypixel_no_profiles.json");
const HYPIXEL_INVALID_KEY: &str = include_str!("fixtures/hypixel_invalid_key.json");

const POLARBLUNK: &str = "02dc5178f7ec425484011a57a7442a2f";

// Each token gets its own user, so the cooldown refuses no lookup.
fn level_slash(player: &str, token: &str) -> Event {
    let user = token.bytes().map(u64::from).sum();
    Event::SlashCommand(SlashCommand {
        interaction: interaction(token),
        name: "level".into(),
        arguments: vec![player.into()],
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(user).unwrap(),
        author: super::user("Alice"),
        roles: Vec::new(),
    })
}

fn uuid(name: &str) -> Fetch {
    Fetch::Uuid(name.into())
}

fn profiles(uuid: &str) -> Fetch {
    Fetch::Profiles(uuid.into())
}

fn answered(fetch: Fetch, status: u16, body: &str) -> Event {
    fetched_with_limit(fetch, status, body, None)
}

fn fetches(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect()
}

fn deferred(token: &str) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: Response::Deferred { ephemeral: false },
    }
}

fn edited(token: &str, embed: Embed) -> Action {
    Action::EditResponse {
        token: token.into(),
        embed,
    }
}

fn failed(text: &str) -> Embed {
    answer("SkyBlock Level", text, RED)
}

// PolarBlunk's selected profile, Apple, has 53923 experience. The embed shows the facts of
// the game line.
fn polarblunk_level() -> Embed {
    Embed {
        author: Some("PolarBlunk".into()),
        icon_url: Some("https://mc-heads.net/avatar/PolarBlunk".into()),
        color: GREEN,
        description: String::new(),
        fields: vec![
            ("SkyBlock Level".into(), "539".into()),
            ("Total XP".into(), "53,923".into()),
            ("XP for level 540".into(), "77".into()),
            ("Profile".into(), "Apple".into()),
        ],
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
        core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now),
        [edited("t1", polarblunk_level())]
    );
}

#[test]
fn game_level_replies_in_one_line_and_on_discord() {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now);
    actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let (sent, posted): (Vec<Action>, Vec<Action>) = actions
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
    assert_eq!(
        posted,
        [
            chat_post(
                GUILD_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["!level PolarBlunk"])],
                Chat::Guild,
                1
            ),
            embeds_to(
                GUILD_CHANNEL,
                vec![embed(None, "KRISTIAAAAAAAAAN", GRAY, &[reply])]
            ),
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
    let (mut core, now) = connected_core_with(Settings {
        lookups: false,
        ..settings()
    });
    core.handle(Event::Connected(Side::Discord), now);
    let text = "Lookups are not configured on this bridge.";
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
            .flat_map(|event| core.handle(event, now))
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
    let [Action::EditResponse { embed, .. }] = actions.as_slice() else {
        panic!("expected exactly one EditResponse action");
    };
    assert_eq!(
        embed.fields,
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
fn responses_are_cached_until_they_expire() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now);
    let later = now + Duration::from_secs(3599);
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t2"), later),
        [deferred("t2"), edited("t2", polarblunk_level())]
    );
    // The profiles expire after an hour, and the name after 14 days.
    let expired = now + Duration::from_secs(3600);
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t3"), expired),
        [deferred("t3"), Action::Fetch(profiles(POLARBLUNK))]
    );
    core.handle(
        answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK),
        expired,
    );
    let fourteen_days = Duration::from_secs(14 * 24 * 3600);
    let name_cached = now + fourteen_days - Duration::from_secs(1);
    assert_eq!(
        fetches(core.handle(level_slash("PolarBlunk", "t4"), name_cached)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        fetches(core.handle(level_slash("PolarBlunk", "t5"), now + fourteen_days)),
        [Action::Fetch(uuid("polarblunk"))]
    );
}

#[test]
fn lookups_of_one_player_share_one_fetch() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t2"), now),
        [deferred("t2")]
    );
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(
        core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now),
        [
            edited("t1", polarblunk_level()),
            edited("t2", polarblunk_level()),
        ]
    );
}

#[test]
fn hypixel_fetches_wait_while_the_rate_limit_is_used_up() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let used_up = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(30),
    };
    core.handle(
        fetched_with_limit(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK, Some(used_up)),
        now,
    );
    // Steve's name resolves at once, because the Mojang API has its own limit.
    assert_eq!(
        fetches(core.handle(line("Guild > [VIP] Steve [Member]: !level"), at(1))),
        [Action::Fetch(uuid("steve"))]
    );
    let steve = "0123456789abcdef0123456789abcdef";
    let mojang_steve = format!(r#"{{"id":"{steve}","name":"Steve"}}"#);
    assert_eq!(
        without_last_seen(core.handle(answered(uuid("steve"), 200, &mojang_steve), at(1))),
        []
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(29))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(30))),
        [Action::Fetch(profiles(steve))]
    );
}

#[test]
fn a_throttled_fetch_is_sent_again_after_the_reset() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let throttled = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(20),
    };
    assert_eq!(
        core.handle(
            fetched_with_limit(
                profiles(POLARBLUNK),
                429,
                r#"{"success":false,"cause":"Key throttle","throttle":true}"#,
                Some(throttled),
            ),
            now,
        ),
        []
    );
    let reset = now + Duration::from_secs(20);
    assert_eq!(
        fetches(core.handle(Event::Tick, reset)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(
            answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK),
            reset
        ),
        [edited("t1", polarblunk_level())]
    );
}

#[test]
fn a_throttle_without_a_reset_time_pauses_for_a_minute() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    let steve = "0123456789abcdef0123456789abcdef";
    let mojang_steve = format!(r#"{{"id":"{steve}","name":"Steve"}}"#);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(level_slash("steve", "t2"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    core.handle(answered(uuid("steve"), 200, &mojang_steve), now);
    let used_up = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(10),
    };
    core.handle(
        fetched_with_limit(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK, Some(used_up)),
        now,
    );
    // That pause is over, and no tick ended it before Steve's throttle came back.
    assert_eq!(
        fetches(core.handle(answered(profiles(steve), 429, "{}"), at(10))),
        []
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(69))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(70))),
        [Action::Fetch(profiles(steve))]
    );
}

#[test]
fn fetches_in_flight_count_against_the_rate_limit() {
    let (mut core, now) = ready_core();
    let steve = "0123456789abcdef0123456789abcdef";
    let mojang_steve = format!(r#"{{"id":"{steve}","name":"Steve"}}"#);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let one_left = RateLimit {
        remaining: 1,
        reset: Duration::from_secs(200),
    };
    core.handle(
        fetched_with_limit(
            profiles(POLARBLUNK),
            200,
            HYPIXEL_POLARBLUNK,
            Some(one_left),
        ),
        now,
    );
    core.handle(level_slash("steve", "t2"), now);
    assert_eq!(
        fetches(core.handle(answered(uuid("steve"), 200, &mojang_steve), now)),
        [Action::Fetch(profiles(steve))]
    );
    // The one request left is on its way, so Alex's fetch waits for its answer.
    let mojang_alex = r#"{"id":"fedcba9876543210fedcba9876543210","name":"Alex"}"#;
    core.handle(level_slash("alex", "t3"), now);
    assert_eq!(
        fetches(core.handle(answered(uuid("alex"), 200, mojang_alex), now)),
        []
    );
    let two_left = RateLimit {
        remaining: 2,
        reset: Duration::from_secs(200),
    };
    assert_eq!(
        fetches(core.handle(
            fetched_with_limit(profiles(steve), 200, HYPIXEL_NO_PROFILES, Some(two_left)),
            now,
        )),
        [Action::Fetch(profiles("fedcba9876543210fedcba9876543210"))]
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
    let (mut core, now) = ready_core();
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
    let (mut core, now) = connected_core_with(Settings {
        filtered_words: vec!["badword".into()],
        ..settings()
    });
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

#[test]
fn unusable_responses_are_not_cached() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    assert_eq!(
        core.handle(answered(uuid("polarblunk"), 200, "not json"), now),
        [edited(
            "t1",
            failed("The Mojang API is not available. Try again later.")
        )]
    );
    assert_eq!(
        fetches(core.handle(level_slash("polarblunk", "t2"), now)),
        [Action::Fetch(uuid("polarblunk"))]
    );
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(
        core.handle(
            answered(profiles(POLARBLUNK), 200, r#"{"success":false}"#),
            now
        ),
        [edited(
            "t2",
            failed("The Hypixel API is not available. Try again later.")
        )]
    );
    assert_eq!(
        fetches(core.handle(level_slash("polarblunk", "t3"), now)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
}
