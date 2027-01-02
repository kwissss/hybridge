use super::auto_ranks::profile;
use super::bans::ban;
use super::coleweight::{at_place, coleweight, has_none, hidden, turn_coleweight_off};
use super::failed_reads::{UNAVAILABLE, no_answer};
use super::guild_keys::{GUILD, ONLY_MEMBERS, keys, sent, steve_in_the_guild};
use super::lookups::{HYPIXEL_NO_PROFILES, answered, edited, profiles, uuid};
use super::members_page::fetches;
use super::mojang_limits::limit;
use super::panel::{member_press, panel_press};
use super::player_links::{MOJANG_STEVE, directory_knows, link};
use super::request_causes::logged;
use super::waitlist_level::deferred;
use super::*;

const LEVEL_MET: &str = "✅ SkyBlock level 200 (has **212**)";
const PLACE_MET: &str = "✅ Top 1,000 in Coleweight (is **#940**)";
const NOT_ALL: &str = "Hybridge can't check everything.";

fn both() -> Settings {
    settings()
        .with_min_level(200)
        .with_coleweight(true)
        .with_max_coleweight_place(Some(1_000))
}

// Steve (8) is linked, and the bridge knows the names of Steve and Alex.
fn kept() -> Kept {
    Kept {
        links: vec![link(8, "Steve")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

fn asks_as(user: u64, roles: &[u64], player: &str) -> Event {
    let mut event = slash_with_roles("requirements", user, "t1", roles);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

fn asks(user: u64, player: &str) -> Event {
    asks_as(user, &[], player)
}

fn level_of(level: u64) -> Event {
    // 100 experience is one SkyBlock level.
    fetched(profiles(STEVE), &profile(STEVE, level * 100))
}

fn place(place: u32) -> Event {
    fetched(coleweight(STEVE), &at_place(place))
}

fn card(color: u32, lines: &[&str]) -> Card {
    Card::in_depth(color, Some(STEVE), vec![lines.join("\n")], Vec::new())
}

// The last answer of the bridge, after each of these answers of the services.
fn shown(settings: Settings, answers: Vec<Event>) -> Card {
    let (mut core, now) = ready_core_with((settings, kept()));
    let mut actions = core.handle(asks(8, "Steve"), now);
    assert_eq!(actions[0], deferred("t1"), "only the member sees the wait");
    for answer in answers {
        actions = core.handle(answer, now);
    }
    edit_of(&actions)
}

fn edit_of(actions: &[Action]) -> Card {
    let edits: Vec<_> = (actions.iter())
        .filter_map(|action| match action {
            Action::EditResponse { card, .. } => Some(card.clone()),
            _ => None,
        })
        .collect();
    let [card] = edits.as_slice() else {
        panic!("one answer: {actions:?}");
    };
    card.clone()
}

fn refusal(text: &str) -> Action {
    Action::Respond {
        interaction: interaction("t1"),
        response: Response::PrivateCard(answer("Requirements", text, RED)),
    }
}

#[test]
fn a_player_sees_which_minimums_they_meet() {
    for (level, at, color, lines) in [
        (
            212,
            940,
            GREEN,
            ["**Steve** meets the requirements.", LEVEL_MET, PLACE_MET],
        ),
        (
            212,
            1_240,
            RED,
            [
                "**Steve** doesn't meet the requirements yet.",
                LEVEL_MET,
                "❌ Top 1,000 in Coleweight (is **#1,240**)",
            ],
        ),
        (
            199,
            1_240,
            RED,
            [
                "**Steve** doesn't meet the requirements yet.",
                "❌ SkyBlock level 200 (has **199**)",
                "❌ Top 1,000 in Coleweight (is **#1,240**)",
            ],
        ),
    ] {
        let answer = shown(both(), vec![level_of(level), place(at)]);
        assert_eq!(answer, card(color, &lines));
    }
}

#[test]
fn a_minimum_that_is_not_set_gets_no_line_and_no_request() {
    let (mut core, now) = ready_core_with((settings().with_min_level(200), kept()));
    let actions = core.handle(asks(8, ""), now);
    let by = Cause::Command("requirements", Person::Discord(NonZeroU64::new(8).unwrap()));
    assert_eq!(
        actions,
        [
            deferred("t1"),
            logged("profiles", HypixelKey::Application, by),
            Action::Fetch(profiles(STEVE)),
        ]
    );
    let expected = card(GREEN, &["**Steve** meets the requirements.", LEVEL_MET]);
    assert_eq!(
        without_player_history(core.handle(level_of(212), now)),
        [edited("t1", expected.clone())]
    );

    let only_place = both().with_min_level(0);
    let expected = card(GREEN, &["**Steve** meets the requirements.", PLACE_MET]);
    assert_eq!(shown(only_place, vec![place(940)]), expected);
}

#[test]
fn without_a_minimum_the_command_asks_nobody() {
    let (mut core, now) = ready_core_with((settings(), Kept::default()));
    for (user, player) in [(8, "Steve"), (9, "")] {
        let answer = untitled("This guild has no requirements.", GREEN);
        assert_eq!(
            core.handle(asks(user, player), now),
            [Action::Respond {
                interaction: interaction("t1"),
                response: Response::PrivateCard(answer),
            }]
        );
    }
}

#[test]
fn a_player_without_a_skyblock_profile_does_not_meet_a_minimum_level() {
    let no_profile = fetched(profiles(STEVE), HYPIXEL_NO_PROFILES);
    let expected = card(
        RED,
        &[
            "**Steve** doesn't meet the requirements yet.",
            "❌ SkyBlock level 200 (no SkyBlock profile)",
        ],
    );
    let only_level = settings().with_min_level(200);
    assert_eq!(shown(only_level, vec![no_profile]), expected);
}

#[test]
fn a_check_that_cannot_run_says_why() {
    let no_level = |why: &str| format!("⚠️ SkyBlock level 200 (not checked). {why}");
    let no_place = |why: &str| format!("⚠️ Top 1,000 in Coleweight (not checked). {why}");
    let no_key = "Lookups need a Hypixel key. The person who hosts the bridge can set one.";
    let hidden_api = fetched(coleweight(STEVE), &hidden());
    let not_met = "❌ Top 1,000 in Coleweight (is **#1,240**)";
    for (label, settings, answers, level, at) in [
        (
            "a hidden API",
            both(),
            vec![level_of(212), hidden_api],
            LEVEL_MET.to_string(),
            "⚠️ Top 1,000 in Coleweight (SkyBlock API is hidden)".into(),
        ),
        (
            "no API key",
            both().with_lookups(false),
            vec![place(940)],
            no_level(no_key),
            PLACE_MET.into(),
        ),
        (
            "a failed read of the level, and a place that is not met",
            both(),
            vec![no_answer(&profiles(STEVE)), place(1_240)],
            no_level(UNAVAILABLE),
            not_met.into(),
        ),
        (
            "a failed read of the place",
            both(),
            vec![level_of(212), answered(coleweight(STEVE), 502, "")],
            LEVEL_MET.into(),
            no_place("The Coleweight service didn't answer. Try again later."),
        ),
        (
            "a player without a Coleweight",
            both(),
            vec![level_of(212), has_none(STEVE)],
            LEVEL_MET.into(),
            no_place("ninjune.dev has no Coleweight for this player."),
        ),
        (
            "Coleweight is off",
            both().with_coleweight(false),
            vec![level_of(212)],
            LEVEL_MET.into(),
            no_place("Coleweight is off. An admin can turn it on in /config."),
        ),
    ] {
        let expected = card(YELLOW, &[NOT_ALL, &level, &at]);
        assert_eq!(shown(settings, answers), expected, "{label}");
    }
}

#[test]
fn the_guild_key_alone_checks_the_level_of_a_member_only() {
    let only_guild = || keys(false, true).with_min_level(200);
    let (mut core, now) = steve_in_the_guild(only_guild());
    let asked = core.handle(asks(8, "Steve"), now);
    assert_eq!(sent(&asked), [(profiles(STEVE), GUILD)]);
    assert_eq!(
        edit_of(&core.handle(level_of(212), now)),
        card(GREEN, &["**Steve** meets the requirements.", LEVEL_MET])
    );

    let asked = core.handle(asks(9, "PolarBlunk"), now);
    assert_eq!(sent(&asked), []);
    let why = format!("⚠️ SkyBlock level 200 (not checked). {ONLY_MEMBERS}");
    let expected = format!("{NOT_ALL}\n{why}");
    assert_eq!(whole_text(&edit_of(&asked)), expected);
}

#[test]
fn a_member_without_a_link_names_a_player() {
    let (mut core, now) = ready_core_with((both(), kept()));
    let text = "Name a player, for example /requirements PolarBlunk, or link your Minecraft account with /link.";
    for (user, player) in [(9, ""), (10, "me")] {
        assert_eq!(core.handle(asks(user, player), now), [refusal(text)]);
    }
    let named = core.handle(asks(11, "Steve"), now);
    assert_eq!(fetches(&named), [&profiles(STEVE)]);
}

#[test]
fn a_new_name_is_looked_up_first_and_an_unknown_one_gets_an_answer() {
    let not_found = |text: &str| edited("t1", answer("Requirements", text, RED));
    let (mut core, now) = ready_core_with((both(), Kept::default()));
    let waits = core.handle(asks(8, "Steve"), now);
    assert_eq!(waits, [deferred("t1"), Action::Fetch(uuid("steve"))]);
    let found = core.handle(fetched(uuid("steve"), MOJANG_STEVE), now);
    assert_eq!(fetches(&found), [&profiles(STEVE)]);

    core.handle(asks(9, "OldSteve"), now);
    let unknown = core.handle(answered(uuid("oldsteve"), 404, ""), now);
    assert_eq!(unknown, [not_found("No player is named OldSteve.")]);

    core.handle(asks(10, "Alex"), now);
    let limited = core.handle(limit(uuid("alex"), 240), now);
    let text = "Mojang limits the bridge right now. Try again in 4m.";
    assert!(limited.contains(&not_found(text)), "{limited:?}");
}

#[test]
fn only_an_officer_sees_a_ban() {
    let until = wall(3_600);
    let banned = "🚫 Steve is banned from the guild until <t:1700003600:f>.";
    let met = "**Steve** meets the requirements.";
    let none = "This guild has no requirements.";
    let level = settings().with_min_level(200);
    for (settings, roles, lines) in [
        (
            level.clone(),
            &[OFFICER_ROLE][..],
            vec![met, LEVEL_MET, banned],
        ),
        (level.clone(), &[ADMIN_ROLE], vec![met, LEVEL_MET, banned]),
        (level, &[], vec![met, LEVEL_MET]),
        (self::settings(), &[OFFICER_ROLE], vec![none, banned]),
    ] {
        let kept = Kept {
            bans: vec![ban("griefing", Some(until))],
            ..kept()
        };
        let (mut core, now) = ready_core_with((settings, kept));
        let mut actions = core.handle(asks_as(9, roles, "Steve"), now);
        actions.extend(core.handle(level_of(212), now));
        assert_eq!(edit_of(&actions), card(GREEN, &lines), "{roles:?}");
    }
}

// Any member can ask about any player.
#[test]
fn many_questions_about_a_player_share_a_read_also_after_a_failure() {
    for (level, at) in [
        (level_of(212), place(940)),
        (
            no_answer(&profiles(STEVE)),
            answered(coleweight(STEVE), 502, ""),
        ),
    ] {
        let (mut core, now) = ready_core_with((both(), kept()));
        core.handle(asks(8, "Steve"), now);
        let again = "Wait a few seconds before you use /requirements again.";
        let later = now + Duration::from_secs(9);
        assert_eq!(core.handle(asks(8, "Alex"), later), [refusal(again)]);
        core.handle(level, now);
        core.handle(at, now);
        for user in 10..20 {
            let asked = core.handle(asks(user, "Steve"), later);
            assert_eq!(fetches(&asked), Vec::<&Fetch>::new());
            edit_of(&asked);
        }
    }
}

#[test]
fn two_members_who_ask_at_once_both_get_the_answer() {
    let (mut core, now) = ready_core_with((both(), kept()));
    core.handle(asks(8, "Steve"), now);
    core.handle(asks(9, "Steve"), now);
    core.handle(level_of(212), now);
    let edits = core.handle(place(940), now);
    assert_eq!(edits.len(), 2, "{edits:?}");
}

#[test]
fn an_old_read_shows_its_time() {
    let (mut core, now) = ready_core_with((settings().with_min_level(200), kept()));
    core.handle(asks(8, "Steve"), now);
    core.handle(level_of(199), now);
    let later = now + Duration::from_secs(1_800);
    let lines = [
        "**Steve** doesn't meet the requirements yet.",
        "❌ SkyBlock level 200 (has **199**)",
    ];
    let mut expected = card(RED, &lines);
    expected
        .sections
        .push("-# Updated <t:1700000002:R>.".into());
    let answer = edit_of(&core.handle(asks(8, "Steve"), later));
    assert_eq!(answer, expected);
}

// An admin changes the settings while the bridge waits for the level.
#[test]
fn the_settings_at_the_answer_count() {
    let opens = |core: &mut Core, now| {
        core.handle(
            member_press("open:joining", &[], &[ADMIN_ROLE], false, "t9"),
            now,
        );
    };
    let changes = |core: &mut Core, control: &str, value: &str, now| {
        core.handle(panel_press(control, &[value], "b9"), now);
    };
    let (mut core, now) = ready_core_with((settings().with_min_level(200), kept()));
    core.handle(asks(8, "Steve"), now);
    opens(&mut core, now);
    changes(&mut core, "text:joining.min_level", "0", now);
    let answer = edit_of(&core.handle(level_of(212), now));
    assert_eq!(answer, card(GREEN, &["This guild has no requirements."]));

    let on = settings().with_min_level(200).with_coleweight(true);
    let (mut core, now) = ready_core_with((on, kept()));
    core.handle(asks(8, "Steve"), now);
    opens(&mut core, now);
    changes(&mut core, "text:joining.max_coleweight_place", "1000", now);
    let next = core.handle(level_of(212), now);
    assert_eq!(fetches(&next), [&coleweight(STEVE)]);
    turn_coleweight_off(&mut core, now);
    let answer = edit_of(&core.handle(place(940), now));
    let met = "**Steve** meets the requirements.";
    assert_eq!(answer, card(GREEN, &[met, LEVEL_MET, PLACE_MET]));
}

#[test]
fn only_the_member_sees_that_a_tagged_member_has_no_link() {
    let (mut core, now) = ready_core_with((both(), kept()));
    let text =
        "This Discord member has no linked Minecraft account. Type their Minecraft name instead.";
    assert_eq!(
        core.handle(asks(8, "<@55>"), now),
        [Action::Respond {
            interaction: interaction("t1"),
            response: Response::PrivateCard(answer("Requirements", text, RED)),
        }]
    );
    let checked = core.handle(asks(9, "<@8>"), now);
    assert_eq!(checked[0], deferred("t1"));
}
