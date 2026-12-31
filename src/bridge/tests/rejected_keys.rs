// A key pauses for 5 minutes after Hypixel rejects it.
use super::accounts::link_slash;
use super::auto_ranks::profile;
use super::guild_key_refusals::{CLOSED, INVALID, OUTSIDE, alerts, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, sent, steve_in_the_guild, top_week};
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::BRIDGE_ACCOUNT;
use super::old_name_bridge::{Bridge, TOO_OLD, kept};
use super::panel::{open, text};
use super::player_links::named;
use super::*;

pub(super) const API_KEY_REFUSED: &str =
    "Hypixel refuses the bridge's API key. The person who hosts the bridge can replace it.";
pub(super) const GUILD_KEY_REFUSED: &str =
    "Hypixel refuses the bridge's Guild key. The person who hosts the bridge can replace it.";

type Named = (&'static str, PlayerUuid);
const MEMBERS: [Named; 2] = [("Steve", STEVE), ("TIDEWATERRRRRRRR", BRIDGE_ACCOUNT)];
const OUTSIDERS: [Named; 2] = [("PolarBlunk", POLARBLUNK), ("Alex", ALEX)];

struct Case {
    key: HypixelKey,
    players: [Named; 2],
    refusal: &'static str,
    check: Fetch,
    other: (HypixelKey, Named),
}

const CASES: [Case; 2] = [
    Case {
        key: GUILD,
        players: MEMBERS,
        refusal: GUILD_KEY_REFUSED,
        check: Fetch::GuildKeyCheck,
        other: (APPLICATION, OUTSIDERS[0]),
    },
    Case {
        key: APPLICATION,
        players: OUTSIDERS,
        refusal: API_KEY_REFUSED,
        check: Fetch::KeyCheck,
        other: (GUILD, MEMBERS[0]),
    },
];

// Both keys are set.
struct World {
    core: Core,
    start: Instant,
    // Each question comes from another member, because each has a cooldown.
    asked: u64,
}

impl World {
    fn new() -> Self {
        let mut start = ranked_kept();
        let outsiders = super::player_links::directory_knows(&["PolarBlunk", "Alex"]);
        start.player_names.extend(outsiders);
        let (core, start) = ranked_core_with((keys(true, true), start));
        Self {
            core,
            start,
            asked: 0,
        }
    }

    fn at(&mut self, second: u64, event: Event) -> Vec<Action> {
        let now = self.start + Duration::from_secs(second);
        self.core.handle(event, now)
    }

    fn asks(&mut self, second: u64, (name, _): Named) -> Vec<Action> {
        self.asked += 1;
        let ask = prefix_from(self.asked, &format!("!level {name}"));
        self.at(second, ask)
    }

    fn sends(&mut self, second: u64, player: Named, key: HypixelKey) -> Vec<Action> {
        let asked = self.asks(second, player);
        assert_eq!(sent(&asked), [(profiles(player.1), key)], "{second}");
        asked
    }

    // Whoever asked about the player gets the text. Gives the number of alerts.
    fn rejects(&mut self, second: u64, (_, uuid): Named, expected: &str) -> usize {
        let ended = self.at(second, refused(profiles(uuid), INVALID));
        let alerts = alerts(&ended).len();
        self.says(second, ended, expected);
        alerts
    }

    fn says(&mut self, second: u64, actions: Vec<Action>, expected: &str) {
        let now = self.start + Duration::from_secs(second);
        assert_eq!(answers(&mut self.core, actions, now), [gc(expected)]);
    }

    fn refuses(&mut self, second: u64, player: Named, expected: &str) {
        let asked = self.asks(second, player);
        assert_eq!(sent(&asked), [], "{second}");
        self.says(second, asked, expected);
    }
}

#[test]
fn a_lookup_of_another_player_sends_no_request_for_5_minutes_after_the_rejection() {
    for case in CASES {
        let [first, second] = case.players;
        let mut world = World::new();
        world.sends(0, first, case.key);
        assert_eq!(world.rejects(10, first, case.refusal), 1);
        world.refuses(20, second, case.refusal);
        world.refuses(309, second, case.refusal);
        world.sends(310, second, case.key);
        // The state and the one alert outlive the pause.
        let now = world.start + Duration::from_secs(310);
        let overview = text(&open(&mut world.core, now));
        let state = format!("{}: rejected by Hypixel", case.key.label());
        assert!(overview.contains(&state), "{overview}");
        assert_eq!(world.rejects(311, second, case.refusal), 0);
        world.refuses(320, first, case.refusal);
    }
}

#[test]
fn a_rejected_key_check_pauses_the_key_too() {
    for case in CASES {
        let mut world = World::new();
        world.at(0, Event::CheckKey);
        world.at(0, refused(case.check, INVALID));
        world.refuses(10, case.players[0], case.refusal);
    }
}

#[test]
fn a_kept_answer_still_counts_and_the_other_key_still_sends() {
    for case in CASES {
        let [first, second] = case.players;
        let mut world = World::new();
        world.sends(0, first, case.key);
        let level = format!(
            "SkyBlock level for {} (Apple): 12 | Total XP: 1,234 | XP for level 13: 66",
            first.0
        );
        let read = world.at(0, fetched(profiles(first.1), &profile(first.1, 1234)));
        world.says(0, read, &level);
        world.sends(10, second, case.key);
        world.rejects(10, second, case.refusal);
        world.refuses(20, second, case.refusal);
        let asked = world.asks(30, first);
        assert_eq!(sent(&asked), []);
        world.says(30, asked, &level);
        let (key, player) = case.other;
        world.sends(40, player, key);
    }
}

#[test]
fn a_player_refused_as_outside_the_guild_gets_the_reason_while_the_api_key_pauses() {
    let mut world = World::new();
    world.sends(0, OUTSIDERS[0], APPLICATION);
    world.rejects(0, OUTSIDERS[0], API_KEY_REFUSED);
    let mut asked = world.sends(10, MEMBERS[0], GUILD);
    let ended = world.at(10, refused(profiles(STEVE), OUTSIDE));
    assert_eq!(sent(&ended), []);
    asked.extend(ended);
    world.says(10, asked, API_KEY_REFUSED);
}

#[test]
fn an_answer_that_shows_that_hypixel_knows_the_key_ends_the_pause() {
    let good = |uuid| fetched(profiles(uuid), &profile(uuid, 1234));
    let closed = |uuid| refused(profiles(uuid), CLOSED);
    let [guild, application] = CASES;
    for (case, ends) in [
        (&guild, good as fn(PlayerUuid) -> Event),
        (&guild, closed),
        (&application, good),
    ] {
        let [first, second] = case.players;
        let mut world = World::new();
        world.sends(0, first, case.key);
        world.sends(0, second, case.key);
        world.rejects(10, first, case.refusal);
        world.refuses(20, first, case.refusal);
        world.at(30, ends(second.1));
        world.sends(40, first, case.key);
    }
}

#[test]
fn a_rejection_of_a_request_on_its_way_starts_the_5_minutes_again() {
    for case in CASES {
        let [first, second] = case.players;
        let mut world = World::new();
        world.sends(0, first, case.key);
        world.sends(0, second, case.key);
        world.rejects(0, first, case.refusal);
        world.rejects(200, second, case.refusal);
        world.refuses(499, first, case.refusal);
        world.sends(500, first, case.key);
    }
}

#[test]
fn a_403_with_another_cause_pauses_only_the_api_key() {
    let [guild, application] = CASES;
    let [first, second] = guild.players;
    let mut world = World::new();
    world.sends(0, first, GUILD);
    world.at(0, refused(profiles(first.1), CLOSED));
    world.sends(10, second, GUILD);

    let [first, second] = application.players;
    world.sends(20, first, APPLICATION);
    let ended = world.at(20, refused(profiles(first.1), CLOSED));
    let lines = answers(
        &mut world.core,
        ended,
        world.start + Duration::from_secs(20),
    );
    assert_eq!(lines.last(), Some(&gc(API_KEY_REFUSED)));
    world.refuses(30, second, API_KEY_REFUSED);
}

#[test]
fn a_question_whose_request_is_on_its_way_gets_that_answer_during_the_pause() {
    for case in CASES {
        let [first, second] = case.players;
        let mut world = World::new();
        world.sends(0, first, case.key);
        world.sends(0, second, case.key);
        world.rejects(0, first, case.refusal);
        let mut asked = world.asks(10, second);
        assert_eq!(sent(&asked), []);
        asked.extend(world.at(10, fetched(profiles(second.1), &profile(second.1, 1234))));
        let level = format!(
            "SkyBlock level for {} (Apple): 12 | Total XP: 1,234 | XP for level 13: 66",
            second.0
        );
        let now = world.start + Duration::from_secs(10);
        let lines = answers(&mut world.core, asked, now);
        assert_eq!(lines.last(), Some(&gc(&level)));
    }
}

#[test]
fn a_second_link_during_the_pause_gets_the_kept_answer_about_the_player() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let later = now + Duration::from_secs(300);
    let player = Fetch::Player(STEVE);
    core.handle(link_slash(7, "t1", &["Steve"]), now);
    core.handle(fetched(player, &named(Some("bob"))), now);
    core.handle(prefix_from(1, "!level Steve"), later);
    core.handle(refused(profiles(STEVE), INVALID), later);
    let second = core.handle(link_slash(7, "t2", &["Steve"]), later);
    assert_eq!(sent(&second), []);
    let shown = format!("{second:?}");
    assert!(
        shown.contains("Steve's Hypixel profile names another Discord account."),
        "{shown}"
    );
}

fn rejects_the_api_key(bridge: &mut Bridge) {
    bridge
        .handle(Event::CheckKey)
        .handle(refused(Fetch::KeyCheck, INVALID));
}

#[test]
fn a_read_in_the_background_sends_no_request_during_the_pause() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    rejects_the_api_key(&mut bridge);
    bridge.list_with_old_names(&["OldSteve"]);
    assert_eq!(bridge.guild_data_reads(), 0);
}

#[test]
fn a_read_that_waits_for_another_try_goes_out_for_a_question_during_the_pause() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge.list_with_old_names(&["OldSteve"]);
    let failed = fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 500, "", None);
    bridge.handle(failed);
    rejects_the_api_key(&mut bridge);
    bridge.forget().handle(top_week());
    assert_eq!(bridge.guild_data_reads(), 1);
}
