use super::auto_ranks::{guild, profile, rule};
use super::coleweight::{
    asked as asked_service, at_place, changed, coleweight, hidden, turn_coleweight_off,
};
use super::coleweight_ranks::{placed, with_coleweight};
use super::lookups::{answered, profiles};
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild, fetches};
use super::next_ranks::{answer_card, asked, member_start, start, with_guild_data};
use super::purge::LONG_AGO;
use super::*;
use crate::api::price_tables;

// Recorded on 2026-12-26 from ninjune.dev, the first five of its 5,000 rows.
const LEADERBOARD: &str = include_str!("fixtures/coleweight_leaderboard.json");

// The table that the adapter makes from the recorded rows.
pub(super) fn leaderboard() -> Event {
    let table = price_tables::table(&Fetch::ColeweightLeaderboard, LEADERBOARD);
    fetched(
        Fetch::ColeweightLeaderboard,
        &table.expect("a table of weights"),
    )
}

pub(super) fn alex(body: &str) -> Event {
    fetched(coleweight(ALEX), body)
}

// Alex's answer with the only profile that they have. The recorded one has two.
pub(super) fn one_profile() -> String {
    changed(|body| body["profiles"] = serde_json::json!(["Banana"]))
}

pub(super) fn elite_at(place: u32) -> (Settings, Kept) {
    with_coleweight(start(vec![member_start(), placed("Elite", place)]))
}

// The guild line and the card for !nextrank and /nextrank about Alex, after these answers.
fn both(
    start: impl Fn() -> (Settings, Kept),
    answers: impl Fn() -> Vec<Event>,
) -> (String, String) {
    let (mut core, now) = with_guild_data(start());
    let typed = line("Guild > [MVP+] Alex [Member]: !nextrank");
    let mut actions = core.handle(typed, now);
    for answer in answers() {
        actions.extend(core.handle(answer, now));
    }
    let sent = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let line = line.strip_prefix("gc ").unwrap().to_string();
    let (mut core, now) = with_guild_data(start());
    let mut actions = core.handle(asked("Alex"), now);
    for answer in answers() {
        actions.extend(core.handle(answer, now));
    }
    (line, card_text(&answer_card(actions)))
}

#[test]
fn the_adapter_makes_a_small_table_of_the_weights_in_the_order_of_the_places() {
    assert_eq!(
        price_tables::table(&Fetch::ColeweightLeaderboard, LEADERBOARD).as_deref(),
        Ok("[37045.06,30012.95,29242.84,28251.03,25340.83]")
    );
    let gap =
        r#"[{"rank":1,"name":"A","coleweight":"2.0"},{"rank":3,"name":"B","coleweight":"1.0"}]"#;
    let text = r#"[{"rank":1,"name":"A","coleweight":"lots"}]"#;
    for body in ["[]", "{}", r#"{"error":"none"}"#, "not JSON", gap, text] {
        let table = price_tables::table(&Fetch::ColeweightLeaderboard, body);
        assert!(table.is_err(), "{body}");
    }
}

#[test]
fn nextrank_shows_the_place_and_the_coleweight_that_is_missing_for_it() {
    // Alex has 727.59 coleweight, and place 5 has 25,340.83.
    let answers = || vec![alex(&one_profile()), leaderboard()];
    let (line, card) = both(|| elite_at(5), answers);
    assert_eq!(
        line,
        "Alex's next rank is Elite, with coleweight place 17,745 (needs the top 5 and 24,613.24 more coleweight)."
    );
    assert_eq!(
        card,
        "Alex's next rank is Elite.\ncoleweight place 17,745 (needs the top 5 and 24,613.24 more coleweight)"
    );
}

// The weight of the answer can belong to another profile than the place.
#[test]
fn a_member_in_the_top_5000_misses_the_difference_between_the_two_places() {
    // Place 2 has 30,012.95, and place 4 has 28,251.03.
    for weight in [9.19, 28_251.03, 40_000.0] {
        let body = changed(|body| {
            body["rank"] = 4.into();
            body["coleweight"] = weight.into();
        });
        let (line, card) = both(|| elite_at(2), || vec![alex(&body), leaderboard()]);
        let place = "coleweight place 4 (needs the top 2 and 1,761.92 more coleweight)";
        assert_eq!(line, format!("Alex's next rank is Elite, with {place}."));
        assert_eq!(card, format!("Alex's next rank is Elite.\n{place}"));
    }
}

// The leaderboard can be older than the answer, so the place can have another weight there.
#[test]
fn a_member_in_the_top_5000_with_one_profile_misses_what_their_own_weight_leaves() {
    // Place 2 has 30,012.95, and place 4 has 28,251.03.
    let body = changed(|body| {
        body["rank"] = 4.into();
        body["coleweight"] = 29_000.into();
        body["profiles"] = serde_json::json!(["Banana"]);
    });
    let (_, card) = both(|| elite_at(2), || vec![alex(&body), leaderboard()]);
    assert_eq!(
        card,
        "Alex's next rank is Elite.\n\
         coleweight place 4 (needs the top 2 and 1,012.95 more coleweight)"
    );
}

// The leaderboard has 5,000 places.
#[test]
fn the_last_place_of_the_leaderboard_still_has_a_weight_to_compare() {
    let weights: Vec<u32> = (1..=5_000).map(|place| 20_000 - place).collect();
    let board = || fetched(Fetch::ColeweightLeaderboard, &format!("{weights:?}"));
    let (_, card) = both(|| elite_at(5), || vec![alex(&at_place(5_000)), board()]);
    assert_eq!(
        card,
        "Alex's next rank is Elite.\n\
         coleweight place 5,000 (needs the top 5 and 4,995 more coleweight)"
    );
}

#[test]
fn below_the_leaderboard_only_the_answer_for_one_profile_gives_an_amount() {
    let with = |profiles: serde_json::Value| {
        changed(|body| {
            body["rank"] = 5_001.into();
            body["profiles"] = profiles;
        })
    };
    let without = changed(|body| {
        body["rank"] = 5_001.into();
        body.as_object_mut().unwrap().remove("profiles");
    });
    for (body, reads, amount) in [
        (
            with(serde_json::json!(["Banana"])),
            true,
            " and 24,613.24 more coleweight",
        ),
        (with(serde_json::json!(["Cucumber", "Banana"])), false, ""),
        (with(serde_json::json!([])), false, ""),
        (with("Banana".into()), false, ""),
        (without, false, ""),
    ] {
        let (mut core, now) = with_guild_data(elite_at(5));
        core.handle(asked("Alex"), now);
        let mut actions = core.handle(alex(&body), now);
        let board = asked_service(&actions).contains(&Fetch::ColeweightLeaderboard);
        assert_eq!(board, reads, "{body}");
        if reads {
            actions = core.handle(leaderboard(), now);
        }
        assert_eq!(
            card_text(&answer_card(actions)),
            format!("Alex's next rank is Elite.\ncoleweight place 5,001 (needs the top 5{amount})"),
            "{body}"
        );
    }
}

#[test]
fn a_member_who_meets_the_place_needs_no_leaderboard() {
    let (mut core, now) = with_guild_data(elite_at(5_000));
    let first = core.handle(asked("Alex"), now);
    assert_eq!(asked_service(&first), [coleweight(ALEX)]);
    let answered = core.handle(alex(&at_place(5_000)), now);
    assert_eq!(asked_service(&answered), []);
    assert_eq!(
        card_text(&answer_card(answered)),
        "Alex's next rank is Elite.\n\
         ✅ coleweight place 5,000 (needs the top 5,000)\n\
         They get Elite now."
    );
}

#[test]
fn what_is_not_known_is_left_out_and_the_place_still_shows() {
    let board_failed = || {
        vec![
            alex(&one_profile()),
            answered(Fetch::ColeweightLeaderboard, 502, ""),
        ]
    };
    let unknown = "coleweight place unknown (needs the top 5";
    for (label, answers, text) in [
        (
            "no leaderboard",
            board_failed(),
            "coleweight place 17,745 (needs the top 5)".to_string(),
        ),
        (
            "a failed read",
            vec![answered(coleweight(ALEX), 502, "")],
            format!("{unknown})"),
        ),
        (
            "a hidden API",
            vec![alex(&hidden())],
            format!("{unknown}, SkyBlock API hidden)"),
        ),
    ] {
        let (mut core, now) = with_guild_data(elite_at(5));
        let mut actions = core.handle(asked("Alex"), now);
        for answer in answers {
            actions.extend(core.handle(answer, now));
        }
        assert_eq!(
            card_text(&answer_card(actions)),
            format!("Alex's next rank is Elite.\n{text}"),
            "{label}"
        );
    }
}

// The weight at the place can fall below Alex's own between the two reads.
#[test]
fn no_missing_coleweight_shows_when_the_leaderboard_already_has_less() {
    let body = one_profile().replace("727.59", "26000.5");
    let answers = || vec![alex(&body), leaderboard()];
    let (_, card) = both(|| elite_at(5), answers);
    assert_eq!(
        card,
        "Alex's next rank is Elite.\ncoleweight place 17,745 (needs the top 5)"
    );
}

#[test]
fn the_level_and_the_place_are_read_at_the_same_time() {
    let rules = vec![
        member_start(),
        RankRule {
            global_place: Some(5),
            ..rule("Elite", None, None, Some(200))
        },
    ];
    let level = || fetched(profiles(ALEX), &profile(ALEX, 18_850));
    let expected = "Alex's next rank is Elite.\n\
         SkyBlock level 188 of 200\n\
         coleweight place 17,745 (needs the top 5 and 24,613.24 more coleweight)";
    for level_first in [true, false] {
        let (mut core, now) = with_guild_data(with_coleweight(start(rules.clone())));
        let first = core.handle(asked("Alex"), now);
        let reads = fetches(&first);
        assert!(reads.contains(&&profiles(ALEX)), "{reads:?}");
        assert!(reads.contains(&&coleweight(ALEX)), "{reads:?}");
        let mut answers = [level(), alex(&one_profile())];
        if !level_first {
            answers.reverse();
        }
        let mut actions = Vec::new();
        for answer in answers {
            actions.extend(core.handle(answer, now));
        }
        actions.extend(core.handle(leaderboard(), now));
        assert_eq!(card_text(&answer_card(actions)), expected);
    }
}

// One table serves every member, and a failed read of it stops the next one for a minute.
#[test]
fn the_leaderboard_is_kept_for_ten_minutes() {
    let (mut core, now) = with_guild_data(elite_at(5));
    let asks = |core: &mut Core, second: u64| {
        let at = now + Duration::from_secs(second);
        let mut actions = core.handle(asked("Alex"), at);
        actions.extend(core.handle(alex(&one_profile()), at));
        let read = asked_service(&actions).contains(&Fetch::ColeweightLeaderboard);
        (read, at)
    };
    let (read, at) = asks(&mut core, 0);
    assert!(read);
    core.handle(answered(Fetch::ColeweightLeaderboard, 502, ""), at);
    assert!(!asks(&mut core, 55).0);
    let (read, at) = asks(&mut core, 60);
    assert!(read);
    core.handle(leaderboard(), at);
    assert!(!asks(&mut core, 60 + 595).0);
    assert!(asks(&mut core, 60 + 600).0);
}

// The read of another player gets the throttle while Alex's place is on its way.
#[test]
fn nextrank_reads_no_leaderboard_until_a_throttle_ends() {
    let (mut core, now) = with_guild_data(elite_at(5));
    let wait = Duration::from_secs(30);
    core.handle(asked("Alex"), now);
    let other = core.handle(fun::steve_types("!cw"), now);
    assert_eq!(asked_service(&other), [coleweight(STEVE)]);
    core.handle(coleweight::throttled(STEVE, Some(wait)), now);
    let without_amount = "Alex's next rank is Elite.\ncoleweight place 17,745 (needs the top 5)";
    let answered = core.handle(alex(&one_profile()), now);
    assert_eq!(asked_service(&answered), []);
    assert_eq!(card_text(&answer_card(answered)), without_amount);
    let during = core.handle(asked("Alex"), now + wait - Duration::from_secs(1));
    assert_eq!(asked_service(&during), []);
    assert_eq!(card_text(&answer_card(during)), without_amount);
    // The cooldown of the command ends 3 seconds after the last use.
    let after = core.handle(asked("Alex"), now + wait + Duration::from_secs(2));
    assert_eq!(asked_service(&after), [Fetch::ColeweightLeaderboard]);
}

#[test]
fn a_rank_without_a_place_reads_no_coleweight() {
    let rules = vec![member_start(), rule("Elite", None, Some(300), None)];
    let (mut core, now) = with_guild_data(with_coleweight(start(rules)));
    assert_eq!(asked_service(&core.handle(asked("Alex"), now)), []);
}

#[test]
fn while_coleweight_is_off_nextrank_reads_nothing_and_says_why() {
    let (mut core, now) = with_guild_data(start(vec![member_start(), placed("Elite", 5_000)]));
    let actions = core.handle(asked("Alex"), now);
    assert_eq!(asked_service(&actions), []);
    assert_eq!(
        card_text(&answer_card(actions)),
        "Alex's next rank is Elite.\ncoleweight place unknown (needs the top 5,000, coleweight is off)"
    );
}

// An admin turns coleweight off while the place is on its way.
#[test]
fn nextrank_reads_no_leaderboard_once_coleweight_is_off() {
    let (mut core, now) = with_guild_data(elite_at(5));
    core.handle(asked("Alex"), now);
    turn_coleweight_off(&mut core, now);
    let actions = core.handle(alex(&one_profile()), now);
    assert_eq!(asked_service(&actions), []);
    assert_eq!(
        card_text(&answer_card(actions)),
        "Alex's next rank is Elite.\ncoleweight place unknown (needs the top 5, coleweight is off)"
    );
}

// Alex has this name and is a Member. Steve is Officer, and Carl has this rank between them.
pub(super) fn climbing(name: &str, rank: &str, higher: Vec<RankRule>) -> (Core, Instant) {
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        members_page::listed("[VIP] Steve ●  ", &[false]),
        line(&format!("                             -- {rank} --")),
        members_page::listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        members_page::listed(&format!("[MVP+] {name} ●  "), &[false]),
    ]);
    let rules = [member_start()].into_iter().chain(higher).collect();
    let (settings, kept) = with_coleweight(start(rules));
    let names = [
        (ALEX, name, LONG_AGO),
        (CARL, "Carl", LONG_AGO),
        (STEVE, "Steve", LONG_AGO),
    ];
    let kept = Kept {
        player_names: seen_members(&names).player_names,
        ..kept
    };
    let (mut core, now) = ready_core_with((settings, kept));
    members_page::feed(&mut core, list, now);
    all_permissions(&mut core, now);
    let now = guild_info_answered(&mut core, now);
    let read = fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild());
    card_reads_guild(&mut core, read, now);
    (core, now)
}

// Alex has level 188 and place 17,745, and misses 24,613.24 coleweight for place 5.
pub(super) fn level_and_place_read() -> Vec<Event> {
    vec![
        fetched(profiles(ALEX), &profile(ALEX, 18_850)),
        alex(&one_profile()),
        leaderboard(),
    ]
}

// The line for !nextrank, where the next rank has a name of 16 letters and asks for this level, these
// days and guild experience, and this place. Alex gets Officer.
fn line_with_officer([level, days, experience, place]: [u32; 4]) -> String {
    let (name, rank) = ("Abcdefghijklmnop", "Bcdefghijklmnopq");
    let next = RankRule {
        global_place: Some(place),
        ..rule(rank, Some(experience), Some(days), Some(level))
    };
    let officer = rule("Officer", None, Some(200), None);
    game_line(name, rank, vec![next, officer])
}

fn game_line(name: &str, rank: &str, higher: Vec<RankRule>) -> String {
    let (mut core, now) = climbing(name, rank, higher);
    let typed = line(&format!("Guild > [MVP+] {name} [Member]: !nextrank"));
    let mut actions = core.handle(typed, now);
    for answer in level_and_place_read() {
        actions.extend(core.handle(answer, now));
    }
    let start = format!("gc {name}'s next rank is {rank}");
    let sent = sends_over_time(&mut core, actions, now);
    let line = sent.iter().find_map(|action| match action {
        Action::SendInGame(line) if line.starts_with(&start) => line.strip_prefix("gc "),
        _ => None,
    });
    line.unwrap_or_else(|| panic!("{sent:?}")).into()
}

// The missing coleweight is on the card, so the line of the game can go without it.
#[test]
fn a_game_line_that_is_too_long_leaves_out_the_missing_coleweight() {
    assert_eq!(
        line_with_officer([500, 1_000, 250_000, 5]),
        "Abcdefghijklmnop's next rank is Bcdefghijklmnopq, with SkyBlock level 188 of 500, 231 of 1,000 days in the guild, 60,000 of 250,000 guild experience in 7 days, and coleweight place 17,745 (needs the top 5). They get Officer now."
    );
}

// The second try of a repeated line has room for 211 characters and its ending. The whole line
// takes 211 with a rank of 15 letters, and 212 with one of 16. The level that Alex already has stays.
#[test]
fn the_longest_game_line_that_fits_twice_keeps_the_missing_coleweight() {
    let name = "Abcdefghijklmnop";
    for (rank, place) in [
        (
            "Bcdefghijklmnop",
            "coleweight place 17,745 (needs the top 5 and 24,613.24 more coleweight)",
        ),
        (
            "Bcdefghijklmnopq",
            "coleweight place 17,745 (needs the top 5)",
        ),
    ] {
        let next = RankRule {
            global_place: Some(5),
            ..rule(rank, None, Some(1_000), Some(100))
        };
        assert_eq!(
            game_line(
                name,
                rank,
                vec![next, rule("Officer", None, Some(200), None)]
            ),
            format!(
                "{name}'s next rank is {rank}, with SkyBlock level 188 of 100, 231 of 1,000 days in the guild, and {place}. They get Officer now."
            )
        );
    }
}

// Alex has level 188, 231 days, 60,000 guild experience, and place 17,745.
#[test]
fn a_game_line_that_is_still_too_long_leaves_out_what_the_member_already_has() {
    for (needs, missing) in [
        (
            [100, 200, 250_000, 5],
            ", with 60,000 of 250,000 guild experience in 7 days and coleweight place 17,745 (needs the top 5 and 24,613.24 more coleweight)",
        ),
        (
            [100, 1_000, 250_000, 5],
            ", with 231 of 1,000 days in the guild, 60,000 of 250,000 guild experience in 7 days, and coleweight place 17,745 (needs the top 5)",
        ),
        ([100, 200, 50_000, 20_000], ""),
    ] {
        let line = format!(
            "Abcdefghijklmnop's next rank is Bcdefghijklmnopq{missing}. They get Officer now."
        );
        assert!(line.len() <= 211, "{line}");
        assert_eq!(line_with_officer(needs), line);
    }
}

#[test]
fn an_old_leaderboard_gives_no_amount_after_a_failed_read() {
    let (mut core, now) = with_guild_data(elite_at(5));
    let failed = answered(Fetch::ColeweightLeaderboard, 502, "");
    for (second, board, amount) in [
        (0, Some(leaderboard()), " and 24,613.24 more coleweight"),
        (600, Some(failed), ""),
        (650, None, ""),
    ] {
        let at = now + Duration::from_secs(second);
        let mut actions = core.handle(asked("Alex"), at);
        actions.extend(core.handle(alex(&one_profile()), at));
        let read = asked_service(&actions).contains(&Fetch::ColeweightLeaderboard);
        assert_eq!(read, board.is_some(), "{second}");
        if let Some(board) = board {
            actions.extend(core.handle(board, at));
        }
        assert_eq!(
            card_text(&answer_card(actions)),
            format!(
                "Alex's next rank is Elite.\ncoleweight place 17,745 (needs the top 5{amount})"
            ),
            "{second}"
        );
    }
}
