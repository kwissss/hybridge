// !guild shows any guild on Hypixel by its name.
use super::guild_key_refusals::{INVALID, refused};
use super::guild_keys::{APPLICATION, ONLY_MEMBERS, keys, sent, steve_in_the_guild};
use super::guild_of::NO_GUILD;
use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::player_directory::MOJANG_BOB;
use super::rejected_keys::API_KEY_REFUSED;
use super::request_causes::{lines, member};
use super::*;
use serde_json::{Value, json};

const NO_KEY: &str = "Lookups need a Hypixel key. Ask an admin to set one.";
const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";
const UNKNOWN: &str = "No guild has that name.";
// A settled core is 1,157 days after it.
const CREATED: u64 = 1_600_000_000_000;
const LED_BY_STEVE: &str =
    "Stone Masons [STONE] is level 87 with 112 members, led by Steve, created 3 years ago.";
const LED_BY_NOBODY: &str =
    "Stone Masons [STONE] is level 87 with 112 members, created 3 years ago.";

fn stone_masons() -> Fetch {
    Fetch::GuildByName("stone masons".into())
}

fn asks(user: u64) -> Event {
    prefix_from(user, "!guild stone masons")
}

// A guild whose last member is the Guild Master.
pub(super) fn named(name: &str, tag: &str, exp: u64, created: u64, members: usize) -> Value {
    let master = json!({"uuid": STEVE.as_str(), "rank": "Guild Master", "joined": created});
    let members: Vec<Value> = (1..members)
        .map(|other| json!({"uuid": format!("{other:032x}"), "rank": "Member", "joined": 1}))
        .chain([master])
        .collect();
    json!({"success": true, "guild": {
        "name": name, "tag": tag, "exp": exp, "created": created, "members": members,
    }})
}

fn guild() -> Value {
    named("Stone Masons", "STONE", 239_500_000, CREATED, 112)
}

fn without(field: &str) -> String {
    let mut body = guild();
    body["guild"].as_object_mut().unwrap().remove(field);
    body.to_string()
}

fn led_by(uuid: PlayerUuid) -> String {
    guild().to_string().replace(STEVE.as_str(), uuid.as_str())
}

// The line in the game and the text in the bridge channel.
fn shown(question: Event, body: &str) -> (String, String) {
    let start = settings().with_filtered_words(vec!["badword".into()]);
    let (mut core, now) = steve_in_the_guild(start);
    let mut actions = core.handle(question, now);
    actions.extend(core.handle(fetched(stone_masons(), body), now));
    told(shown_over_time(&mut core, actions, now))
}

#[test]
fn each_answer_shows_in_the_game_and_in_the_bridge_channel() {
    // 12 hours before the time of a settled core.
    let new = named("Stone Masons", "STONE", 0, 1_699_956_803_000, 1);
    let other = |name: &str, tag: &str| named(name, tag, 239_500_000, CREATED, 112).to_string();
    for (label, body, game, bridge) in [
        (
            "with a tag",
            guild().to_string(),
            LED_BY_STEVE,
            "**Stone Masons** [STONE] is level **87** with 112 members, led by Steve, created <t:1600000000:R>.",
        ),
        (
            "without a tag",
            without("tag"),
            "Stone Masons is level 87 with 112 members, led by Steve, created 3 years ago.",
            "**Stone Masons** is level **87** with 112 members, led by Steve, created <t:1600000000:R>.",
        ),
        (
            "without a Guild Master",
            guild().to_string().replace("Guild Master", "Member"),
            LED_BY_NOBODY,
            "**Stone Masons** [STONE] is level **87** with 112 members, created <t:1600000000:R>.",
        ),
        (
            "a new guild",
            new.to_string(),
            "Stone Masons [STONE] is level 0 with 1 member, led by Steve, created 12h ago.",
            "**Stone Masons** [STONE] is level **0** with 1 member, led by Steve, created <t:1699956803:R>.",
        ),
        ("an unknown name", NO_GUILD.into(), UNKNOWN, UNKNOWN),
        ("a failed read", "{}".into(), UNAVAILABLE, UNAVAILABLE),
        (
            "a filtered word",
            other("Badword Club", "STONE"),
            "[censored] Club [STONE] is level 87 with 112 members, led by Steve, created 3 years ago.",
            "[censored] Club [STONE] is level 87 with 112 members, led by Steve, created 3 years ago.",
        ),
        (
            "Markdown and line breaks",
            other("@everyone\n# Lines", "*A*"),
            "@everyone # Lines [*A*] is level 87 with 112 members, led by Steve, created 3 years ago.",
            "**\\@everyone # Lines** [\\*A\\*] is level **87** with 112 members, led by Steve, created <t:1600000000:R>.",
        ),
    ] {
        for question in from_both("!guild stone masons") {
            let (line, post) = shown(question, &body);
            assert_eq!(line, format!("gc {game}"), "{label}");
            assert_eq!(post, bridge, "{label}");
        }
    }
}

// Worked out by hand from the table: 7,500,000 for the first 9 levels, 17,500,000 for the first 13.
#[test]
fn the_level_goes_up_at_each_border_of_the_table() {
    for (exp, level) in [
        (99_999, 0),
        (100_000, 1),
        (249_999, 1),
        (250_000, 2),
        (500_000, 3),
        (1_000_000, 4),
        (1_750_000, 5),
        (2_750_000, 6),
        (4_000_000, 7),
        (5_500_000, 8),
        (7_499_999, 8),
        (7_500_000, 9),
        (10_000_000, 10),
        (17_499_999, 12),
        (17_500_000, 13),
        (20_499_999, 13),
        (20_500_000, 14),
    ] {
        let body = named("Stone Masons", "STONE", exp, CREATED, 112).to_string();
        let (line, _) = shown(asks(7), &body);
        let expected = format!("is level {level} with");
        assert!(line.contains(&expected), "{exp}: {line}");
    }
}

#[test]
fn a_guild_has_its_birthday_when_a_year_is_full() {
    // The time of a settled core is 2023-11-14 22:13:23 UTC.
    for (label, created, age) in [
        ("2022-11-14", 1_668_384_000_000, "1 year"),
        ("2022-11-15", 1_668_470_400_000, "364d 22h"),
        ("2021-11-14", 1_636_848_000_000, "2 years"),
        ("2021-11-15", 1_636_934_400_000, "1 year"),
    ] {
        let body = named("Stone Masons", "STONE", 0, created, 1).to_string();
        let (line, _) = shown(asks(7), &body);
        assert!(
            line.ends_with(&format!("created {age} ago.")),
            "{label}: {line}"
        );
    }
}

#[test]
fn a_question_without_a_name_says_how_to_name_a_guild() {
    for (prefix, expected) in [
        ("!", "Name a guild, for example !guild Stone Masons."),
        ("?", "Name a guild, for example ?guild Stone Masons."),
    ] {
        for question in from_both(&format!("{prefix}guild")) {
            let start = settings().with_command_prefix(prefix.into());
            let (mut core, now) = steve_in_the_guild(start);
            let actions = core.handle(question, now);
            assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
            assert_eq!(answers(&mut core, actions, now), [gc(expected)]);
        }
    }
}

#[test]
fn only_the_application_key_reads_a_guild_by_its_name() {
    for (application, guild_key, text) in [
        (true, true, LED_BY_STEVE),
        (true, false, LED_BY_STEVE),
        (false, true, ONLY_MEMBERS),
        (false, false, NO_KEY),
    ] {
        for question in from_both("!guild stone masons") {
            let (mut core, now) = steve_in_the_guild(keys(application, guild_key));
            let mut actions = core.handle(question, now);
            let expected = (application.then_some((stone_masons(), APPLICATION))).into_iter();
            assert_eq!(sent(&actions), expected.collect::<Vec<_>>());
            if application {
                let read = fetched(stone_masons(), &guild().to_string());
                actions.extend(core.handle(read, now));
            }
            assert_eq!(answers(&mut core, actions, now), [gc(text)]);
        }
    }
}

#[test]
fn the_name_goes_out_as_typed_and_an_answer_counts_for_15_minutes_in_any_case() {
    let post = "**Stone Masons** [STONE] is level **87** with 112 members, led by Steve, created <t:1600000000:R>.";
    let old = "\n-# Updated <t:1700000003:R>.";
    for (second, age) in [(60, ""), (15 * 60 - 1, old)] {
        let (mut core, now) = steve_in_the_guild(settings());
        let typed = core.handle(prefix_from(7, "!guild  STONE   Masons"), now);
        let as_typed = Fetch::GuildByName("STONE Masons".into());
        assert_eq!(fetches(&typed), [&as_typed]);
        core.handle(fetched(as_typed, &guild().to_string()), now);
        let later = now + Duration::from_secs(second);
        let actions = core.handle(asks(8), later);
        assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
        let (_, shown) = told(shown_over_time(&mut core, actions, later));
        assert_eq!(shown, format!("{post}{age}"));
        let end = now + Duration::from_secs(15 * 60);
        assert_eq!(fetches(&core.handle(asks(9), end)), [&stone_masons()]);
    }
}

#[test]
fn a_failed_answer_counts_for_a_minute() {
    let failed = |body: &str| fetched(stone_masons(), body);
    for (label, answer, text) in [
        ("an outage", answered(stone_masons(), 502, ""), UNAVAILABLE),
        (
            "a refused key",
            refused(stone_masons(), INVALID),
            API_KEY_REFUSED,
        ),
        (
            "a failure with status 200",
            failed(r#"{"success":false,"guild":null}"#),
            UNAVAILABLE,
        ),
        (
            "an answer without the guild",
            failed(r#"{"success":true}"#),
            UNAVAILABLE,
        ),
        ("no name", failed(&without("name")), UNAVAILABLE),
        ("no experience", failed(&without("exp")), UNAVAILABLE),
        ("no date", failed(&without("created")), UNAVAILABLE),
        ("no members", failed(&without("members")), UNAVAILABLE),
    ] {
        let (mut core, now) = steve_in_the_guild(settings());
        let mut actions = core.handle(asks(7), now);
        actions.extend(core.handle(answer, now));
        assert_eq!(answers(&mut core, actions, now), [gc(text)], "{label}");
        let at = |second| now + Duration::from_secs(second);
        let actions = core.handle(asks(8), at(59));
        assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{label}");
        assert_eq!(answers(&mut core, actions, at(59)), [gc(text)], "{label}");
        if text == UNAVAILABLE {
            let actions = core.handle(asks(9), at(60));
            assert_eq!(fetches(&actions), [&stone_masons()], "{label}");
        }
    }
}

#[test]
fn a_question_during_another_one_shares_its_request() {
    let (mut core, now) = steve_in_the_guild(settings());
    let mut actions = core.handle(asks(7), now);
    assert_eq!(
        lines(&actions),
        [("guild_by_name", APPLICATION, "guild", member(7))]
    );
    actions.extend(core.handle(prefix_from(8, "!guild Stone Masons"), now));
    actions.extend(core.handle(fetched(stone_masons(), NO_GUILD), now));
    assert_eq!(fetches(&actions), [&stone_masons()]);
    assert_eq!(answers(&mut core, actions, now), [gc(UNKNOWN), gc(UNKNOWN)]);
}

fn names_bob() -> Fetch {
    Fetch::NameOfUuid(BOB)
}

// The answers so far, once the guild that Bob leads came.
fn asked_who_bob_is() -> (Core, Instant) {
    let (mut core, now) = steve_in_the_guild(settings());
    core.handle(asks(7), now);
    let actions = core.handle(fetched(stone_masons(), &led_by(BOB)), now);
    assert_eq!(fetches(&actions), [&names_bob()]);
    assert_eq!(sends(actions), []);
    (core, now)
}

#[test]
fn an_unknown_guild_master_is_looked_up() {
    let (mut core, now) = asked_who_bob_is();
    let later = now + Duration::from_secs(1);
    // A second question waits for the same name.
    let mut actions = core.handle(asks(8), later);
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    actions.extend(core.handle(fetched(names_bob(), MOJANG_BOB), later));
    let expected = LED_BY_STEVE.replace("Steve", "Bob");
    assert_eq!(
        answers(&mut core, actions, later),
        [gc(&expected), gc(&expected)]
    );
}

#[test]
fn an_answer_leaves_out_a_guild_master_whose_name_does_not_come_in_time() {
    let (mut core, now) = asked_who_bob_is();
    let at = |ms| now + Duration::from_millis(ms);
    assert_eq!(sends(core.handle(Event::Tick, at(2_900))), []);
    let actions = core.handle(Event::Tick, at(3_000));
    assert_eq!(answers(&mut core, actions, at(3_000)), [gc(LED_BY_NOBODY)]);
    // The late name shows in the next answer.
    core.handle(fetched(names_bob(), MOJANG_BOB), at(20_000));
    let actions = core.handle(asks(8), at(20_000));
    let expected = LED_BY_STEVE.replace("Steve", "Bob");
    assert_eq!(answers(&mut core, actions, at(20_000)), [gc(&expected)]);
}

#[test]
fn a_failed_lookup_of_the_guild_master_counts_for_a_minute() {
    let (mut core, now) = asked_who_bob_is();
    let actions = core.handle(answered(names_bob(), 503, ""), now);
    assert_eq!(answers(&mut core, actions, now), [gc(LED_BY_NOBODY)]);
    let at = |second| now + Duration::from_secs(second);
    let actions = core.handle(asks(8), at(59));
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    assert_eq!(answers(&mut core, actions, at(59)), [gc(LED_BY_NOBODY)]);
    let actions = core.handle(asks(9), at(65));
    assert_eq!(fetches(&actions), [&names_bob()]);
}
