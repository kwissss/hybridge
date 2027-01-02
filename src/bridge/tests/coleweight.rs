use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::coleweight_gains::gained;
use super::coleweight_rounds::leaderboards_on;
use super::fun::{alex_types, steve_types};
use super::interaction_answers::slash_with;
use super::lookups::{deferred, edited};
use super::panel::{member_press, open, panel_of, panel_press, text};
use super::*;

// Recorded on 2026-12-26 from ninjune.dev, for the owner of the service.
pub(super) const GOOD: &str = include_str!("fixtures/coleweight.json");

const NO_ANSWER: &str = "The Coleweight service didn't answer. Try again later.";
const HIDDEN: &str = "Steve's SkyBlock API is hidden, so there's no Coleweight.";

pub(super) fn coleweight_on() -> Settings {
    settings().with_coleweight(true)
}

// The recorded answer after this change to it.
pub(super) fn changed(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut body: serde_json::Value = serde_json::from_str(GOOD).unwrap();
    change(&mut body);
    body.to_string()
}

pub(super) fn at_place(place: u32) -> String {
    changed(|body| body["rank"] = place.into())
}

// Derived from the source of the service, which starts the total of each category at 0 and adds
// what the API shows. No answer for a hidden API was recorded.
pub(super) fn hidden() -> String {
    changed(|body| {
        body["experience"] = serde_json::json!({"total": 0});
        body["collection"] = serde_json::json!({"total": 0});
        body["coleweight"] = 65.23.into();
    })
}

// Recorded on 2027-01-02, with status 200, for a player whose profiles are gone. A UUID that no
// player has gets the same answer.
pub(super) const NO_COLEWEIGHT: &str = r#"{"code":101,"error":"Unknown1."}"#;

pub(super) fn has_none(uuid: PlayerUuid) -> Event {
    fetched(coleweight(uuid), NO_COLEWEIGHT)
}

pub(super) fn coleweight(uuid: PlayerUuid) -> Fetch {
    Fetch::Coleweight(uuid)
}

pub(super) fn throttled(uuid: PlayerUuid, retry_after: Option<Duration>) -> Event {
    Event::Fetched(Fetched {
        fetch: coleweight(uuid),
        result: Ok(ApiResponse {
            status: 429,
            body: String::new(),
            rate_limit: None,
            retry_after,
        }),
    })
}

// What went to ninjune.dev.
pub(super) fn asked(actions: &[Action]) -> Vec<Fetch> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Fetch(fetch) if fetch.source() == crate::bridge::Source::Coleweight => {
                Some(fetch.clone())
            }
            _ => None,
        })
        .collect()
}

pub(super) fn turn_coleweight_off(core: &mut Core, now: Instant) {
    let open = member_press("open:commands", &[], &[ADMIN_ROLE], false, "t9");
    core.handle(open, now);
    core.handle(panel_press("toggle:coleweight.enabled", &[], "b9"), now);
}

fn knows_both() -> Kept {
    Kept {
        player_names: player_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

fn steve_core() -> (Core, Instant) {
    settled_core_with((coleweight_on(), knows_both()))
}

// The line that Steve gets for !cw after this answer of the service.
fn game_answer(answer: Event) -> String {
    let (mut core, now) = steve_core();
    let request = core.handle(steve_types("!cw"), now);
    assert_eq!(asked(&request), [coleweight(STEVE)]);
    let answered = core.handle(answer, now);
    let sent = sends_over_time(&mut core, answered, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    line.strip_prefix("gc ").unwrap().into()
}

#[test]
fn cw_answers_in_the_game_with_the_weight_the_place_and_the_percentile() {
    let answer = game_answer(fetched(coleweight(STEVE), GOOD));
    assert_eq!(
        answer,
        "Steve (Banana) has 728 Coleweight (#17,745, top 13.33%)."
    );
    assert!(!answer.contains(": "), "{answer}");
}

#[test]
fn cw_names_the_profile_and_rounds_a_weight_from_100_on() {
    let week = |gain| vec![(ALEX, 9, 0.0), (ALEX, 0, gain)];
    let cases = [
        (
            ("Apple", 1_491.08, 6_560, 4.93),
            vec![],
            "Alex (Apple) has 1,491 Coleweight (#6,560, top 4.93%).",
        ),
        (
            ("Grapes", 9.19, 5_938, 4.46),
            vec![],
            "Alex (Grapes) has 9.19 Coleweight (#5,938, top 4.46%).",
        ),
        (
            ("Grapes", 99.99, 5_938, 4.46),
            vec![],
            "Alex (Grapes) has 99.99 Coleweight (#5,938, top 4.46%).",
        ),
        (
            ("Apple", 100.5, 6_560, 4.93),
            vec![],
            "Alex (Apple) has 101 Coleweight (#6,560, top 4.93%).",
        ),
        (
            ("Apple", 1_491.08, 6_560, 4.93),
            week(12.5),
            "Alex (Apple) has 1,491 Coleweight (#6,560, top 4.93%), +12.5 in 7 days.",
        ),
        (
            ("Grapes", 9.19, 5_938, 4.46),
            week(1_234.56),
            "Alex (Grapes) has 9.19 Coleweight (#5,938, top 4.46%), +1,234.56 in 7 days.",
        ),
        (
            ("Apple", 1_491.08, 6_560, 4.93),
            vec![(ALEX, 1, 0.0), (ALEX, 0, 2.5)],
            "Alex (Apple) has 1,491 Coleweight (#6,560, top 4.93%), +2.5 in 1 day.",
        ),
        (
            ("Apple", 1_491.08, 6_560, 4.93),
            week(0.004),
            "Alex (Apple) has 1,491 Coleweight (#6,560, top 4.93%).",
        ),
    ];
    for ((profile, weight, place, percentile), gains, expected) in cases {
        let kept = Kept {
            coleweight: gained(&gains),
            ..members(vec![])
        };
        let (mut core, now, _) = logged_in((leaderboards_on(), kept));
        core.handle(alex_types("!cw"), now);
        let body = changed(|body| {
            body["profile"] = profile.into();
            body["coleweight"] = weight.into();
            body["rank"] = place.into();
            body["percentile"] = percentile.into();
        });
        let answered = core.handle(fetched(coleweight(ALEX), &body), now);
        let sent = sends_over_time(&mut core, answered, now);
        assert_eq!(sent.last(), Some(&gc(expected)));
    }
}

#[test]
fn the_card_adds_the_split_of_the_weight() {
    let (mut core, now) = steve_core();
    let event = slash_with(OTHER_CHANNEL, "coleweight", &["Alex"]);
    assert_eq!(
        core.handle(event, now),
        [deferred("t1"), Action::Fetch(coleweight(ALEX))]
    );
    let facts = facts_section(&[
        ("Coleweight", "727.59"),
        ("Coleweight place", "17,745"),
        ("Leaderboard", "top 13.33%"),
        ("Experience", "139.53"),
        ("Powder", "33.48"),
        ("Collections", "522.83"),
        ("Rest", "31.75"),
        ("Profile", "Banana"),
    ]);
    let card = Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(GREEN),
        head: Some(CardHead::Thumbnail(ALEX)),
        waits: None,
        // The name comes from the player directory, and the service's own one is Ninjune.
        sections: vec!["**Alex**".into(), facts],
        buttons: Vec::new(),
    };
    assert_eq!(
        core.handle(fetched(coleweight(ALEX), GOOD), now),
        [edited("t1", card)]
    );
}

#[test]
fn the_card_escapes_the_name_of_the_profile() {
    let (mut core, now) = steve_core();
    core.handle(slash_with(OTHER_CHANNEL, "coleweight", &["Steve"]), now);
    let body = changed(|body| body["profile"] = "**<@7>**".into());
    let actions = core.handle(fetched(coleweight(STEVE), &body), now);
    let [Action::EditResponse { card, .. }] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!(
        facts_of(card).last(),
        Some(&("Profile".into(), r"\*\*\<\@7>\*\*".into()))
    );
}

#[test]
fn an_answer_without_the_experience_or_the_collections_says_that_the_api_is_hidden() {
    assert_eq!(game_answer(fetched(coleweight(STEVE), &hidden())), HIDDEN);
    for category in ["experience", "collection"] {
        let body = changed(|body| body[category]["total"] = 0.into());
        let answer = game_answer(fetched(coleweight(STEVE), &body));
        assert_eq!(answer, HIDDEN, "{category}");
    }
}

#[test]
fn every_other_answer_counts_as_a_failed_read() {
    let without = |field: &str| changed(|body| body[field] = serde_json::Value::Null);
    let status = |status, body| fetched_with_limit(coleweight(STEVE), status, body, None);
    let answers = [
        // From the source of the service, which sends them with status 200.
        ("102", status(200, "102")),
        ("101 without an error", status(200, r#"{"code":101}"#)),
        ("101 with status 500", status(500, NO_COLEWEIGHT)),
        (
            "an unknown code",
            status(200, r#"{"code":103,"error":"Unknown3."}"#),
        ),
        (
            "429 of Hypixel",
            status(200, r#"{"code":429,"error":"Too many"}"#),
        ),
        (
            "502 of Hypixel",
            status(200, r#"{"code":502,"error":"Bad"}"#),
        ),
        (
            "an exception",
            status(
                200,
                "Missing required parameter (api/coleweight?username=) x",
            ),
        ),
        (
            "unranked",
            status(200, &changed(|body| body["rank"] = "Unranked.".into())),
        ),
        ("place 0", status(200, &at_place(0))),
        (
            "no percentile",
            status(200, &changed(|body| body["percentile"] = "N/A".into())),
        ),
        ("no weight", status(200, &without("coleweight"))),
        ("no experience", status(200, &without("experience"))),
        ("no collections", status(200, &without("collection"))),
        ("no powder", status(200, &without("powder"))),
        ("a server error", status(502, "<html>")),
        (
            "a slow answer",
            Event::Fetched(Fetched {
                fetch: coleweight(STEVE),
                result: Err("operation timed out".into()),
            }),
        ),
        ("a throttle", throttled(STEVE, None)),
    ];
    for (label, answer) in answers {
        assert_eq!(game_answer(answer), NO_ANSWER, "{label}");
    }
}

// The line in the game names no domain, because Hypixel punishes advertising.
#[test]
fn an_answer_that_the_player_has_no_coleweight_says_so_and_only_discord_names_the_service() {
    for (label, body) in [
        ("captured: 101", NO_COLEWEIGHT),
        // Recorded for a name that no player has.
        ("captured: 404", r#"{"code":404,"error":"Name not found."}"#),
    ] {
        assert_eq!(
            game_answer(fetched(coleweight(STEVE), body)),
            "The Coleweight service has no Coleweight for Steve.",
            "{label}"
        );
        let (mut core, now) = steve_core();
        core.handle(slash_with(OTHER_CHANNEL, "coleweight", &["Steve"]), now);
        let text = "ninjune.dev has no Coleweight for Steve.";
        assert_eq!(
            core.handle(fetched(coleweight(STEVE), body), now),
            [edited("t1", answer("Coleweight", text, RED))],
            "{label}"
        );
    }
}

#[test]
fn a_name_that_no_player_has_never_goes_to_the_service() {
    let (mut core, now) = steve_core();
    let event = slash_with(OTHER_CHANNEL, "coleweight", &["nobody"]);
    let uuid = Fetch::UuidOfName("nobody".into());
    assert_eq!(
        core.handle(event, now),
        [deferred("t1"), Action::Fetch(uuid.clone())]
    );
    assert_eq!(
        core.handle(fetched_with_limit(uuid, 404, "", None), now),
        [edited(
            "t1",
            answer("Coleweight", "No player is named nobody.", RED)
        )]
    );
}

#[test]
fn a_member_without_a_link_has_to_name_a_player() {
    let (mut core, now) = steve_core();
    let actions = core.handle(slash_with(OTHER_CHANNEL, "coleweight", &[""]), now);
    assert_eq!(asked(&actions), []);
    let hint = "Name a player, for example /coleweight PolarBlunk, or link your Minecraft account with /link.";
    assert_eq!(
        actions,
        [reply("t1", answer("Coleweight", hint, RED), false)]
    );
}

#[test]
fn an_answer_counts_for_a_minute_also_a_failed_one() {
    for answer in [
        fetched(coleweight(ALEX), GOOD),
        fetched(coleweight(ALEX), &hidden()),
        has_none(ALEX),
        fetched_with_limit(coleweight(ALEX), 502, "", None),
    ] {
        let (mut core, now) = steve_core();
        let at = |seconds| now + Duration::from_secs(seconds);
        let slash = || slash_with(OTHER_CHANNEL, "coleweight", &["Alex"]);
        assert_eq!(asked(&core.handle(slash(), now)), [coleweight(ALEX)]);
        core.handle(answer, now);
        let cached = core.handle(slash(), at(59));
        assert_eq!(asked(&cached), []);
        assert!(matches!(
            cached.as_slice(),
            [_, Action::EditResponse { .. }]
        ));
        // Steve has a cooldown of his own.
        let later = core.handle(steve_types("!cw Alex"), at(60));
        assert_eq!(asked(&later), [coleweight(ALEX)]);
    }
}

#[test]
fn two_members_who_ask_for_one_player_share_one_request() {
    let (mut core, now) = steve_core();
    let first = core.handle(slash_with(OTHER_CHANNEL, "coleweight", &["Steve"]), now);
    assert_eq!(asked(&first), [coleweight(STEVE)]);
    let second = core.handle(steve_types("!cw"), now);
    assert_eq!(asked(&second), []);
    let answered = core.handle(fetched(coleweight(STEVE), GOOD), now);
    let edits = (answered.iter()).filter(|action| matches!(action, Action::EditResponse { .. }));
    assert_eq!(edits.count(), 1);
    assert_eq!(sends_over_time(&mut core, answered, now).len(), 1);
}

#[test]
fn no_request_goes_to_the_service_until_a_throttle_ends() {
    for (retry_after, wait) in [
        (Some(Duration::from_secs(120)), 120),
        (None, 60),
        (Some(Duration::MAX), 60),
    ] {
        let (mut core, now) = steve_core();
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(steve_types("!cw"), now);
        core.handle(throttled(STEVE, retry_after), now);
        let refused = core.handle(alex_types("!cw"), at(wait - 1));
        assert_eq!(asked(&refused), [], "{wait}");
        let sent = sends_over_time(&mut core, refused, at(wait - 1));
        assert!(sent.contains(&gc(NO_ANSWER)), "{sent:?}");
        let later = core.handle(steve_types("!cw"), at(wait + 5));
        assert_eq!(asked(&later), [coleweight(STEVE)], "{wait}");
    }
}

#[test]
fn while_coleweight_is_off_cw_is_only_chat_and_asks_nobody() {
    let (mut core, now) = settled_core_with((settings(), knows_both()));
    let actions = core.handle(steve_types("!cw"), now);
    assert_eq!(asked(&actions), []);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    assert_eq!(
        core.handle(slash_with(OTHER_CHANNEL, "coleweight", &["Steve"]), now),
        [reply(
            "t1",
            answer(
                "Coleweight",
                "Coleweight is off. An admin can turn it on in /config.",
                RED
            ),
            true
        )]
    );
}

// An admin turns Coleweight off while Mojang looks up the name.
#[test]
fn a_name_that_arrives_after_coleweight_is_off_never_goes_to_the_service() {
    let off = "Coleweight is off. An admin can turn it on in /config.";
    let polarblunk = || {
        let name = Fetch::UuidOfName("polarblunk".into());
        fetched(name, player_links::MOJANG_POLARBLUNK)
    };
    let (mut core, now) = steve_core();
    let event = slash_with(OTHER_CHANNEL, "coleweight", &["PolarBlunk"]);
    core.handle(event, now);
    turn_coleweight_off(&mut core, now);
    let actions = core.handle(polarblunk(), now);
    assert_eq!(asked(&actions), []);
    assert_eq!(
        without_saves(actions),
        [edited("t1", answer("Coleweight", off, RED))]
    );
    let (mut core, now) = steve_core();
    core.handle(steve_types("!cw PolarBlunk"), now);
    turn_coleweight_off(&mut core, now);
    let actions = core.handle(polarblunk(), now);
    assert_eq!(asked(&actions), []);
    assert_eq!(sends_over_time(&mut core, actions, now), [gc(off)]);
}

#[test]
fn help_lists_coleweight_only_while_it_is_on() {
    for (settings, listed) in [(coleweight_on(), true), (settings(), false)] {
        let (mut core, now) = settled_core_with((settings.clone(), knows_both()));
        let actions = core.handle(slash("help", 7, "t1"), now);
        let [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] = actions.as_slice()
        else {
            panic!("{actions:?}");
        };
        let text = card.sections.join("\n");
        assert_eq!(text.contains("`/coleweight`"), listed, "{text}");
        assert_eq!(text.contains("oleweight"), listed, "{text}");
        let shown = super::help_pages::listed(&settings, "!", "skyblock");
        assert_eq!(shown.contains("!coleweight"), listed, "{shown}");
    }
}

#[test]
fn coleweight_needs_no_api_key() {
    let (mut core, now) = settled_core_with((coleweight_on().with_lookups(false), knows_both()));
    let actions = core.handle(steve_types("!cw"), now);
    assert_eq!(asked(&actions), [coleweight(STEVE)]);
}

#[test]
fn the_commands_page_says_where_coleweight_comes_from() {
    let (mut core, now) = ready_core_with(coleweight_on());
    open(&mut core, now);
    let page = core.handle(panel_press("area:commands", &[], "b1"), now);
    let text = text(panel_of(&page));
    assert!(
        text.contains("**Coleweight**\nThe command cw, join requests, and rank places. The numbers come from ninjune.dev."),
        "{text}"
    );
    assert!(
        text.contains("**↳ Coleweight leaderboards**\nFor Coleweight: cw top, cw week, cw month, and competitions."),
        "{text}"
    );
}
