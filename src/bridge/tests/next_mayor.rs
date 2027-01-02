// `!nextmayor`: the vote for the next mayor and the next special candidate.
use super::live_answers::{from_both, told};
use super::lookups::{answered, prefix_from};
use super::members_page::fetches;
use super::skyblock_events::{ELECTION, OPEN_ELECTION};
use super::*;

// The calendar in Unix seconds, by hand. SkyBlock year 533 starts at 1797760500, and a year takes
// 446400 seconds. Voting opens 181 days of 1200 seconds after the start of its year, and it ends 88
// days after the start of the next one.
const YEAR_534_OPENS: u64 = 1_798_424_100;
const YEAR_534_ENDS: u64 = 1_798_758_900;

const FAILED: &str = "The Hypixel API is not available. Try again later.";

// The core at this time.
pub(super) fn core_at(settings: Settings, time: u64) -> (Core, Instant) {
    // settled_core_with settles 3 seconds after the wall clock of the settings.
    let wall_start = unix_time(time) - Duration::from_secs(3);
    let mut kept = knows_steve();
    kept.player_names[0].at = wall_start;
    settled_core_with((settings.with_wall_start(wall_start), kept))
}

// The line in the game and the text in the bridge channel.
pub(super) fn asked(
    settings: Settings,
    time: u64,
    election: &str,
    asks: Event,
) -> (String, String) {
    let (mut core, now) = core_at(settings, time);
    asked_of(&mut core, now, election, asks)
}

pub(super) fn asked_of(
    core: &mut Core,
    now: Instant,
    election: &str,
    asks: Event,
) -> (String, String) {
    let mut actions = core.handle(asks, now);
    assert_eq!(fetches(&actions), [&Fetch::Election]);
    actions.extend(core.handle(fetched(Fetch::Election, election), now));
    let (line, post) = told(shown_over_time(core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

fn line_at(time: u64, election: &str) -> String {
    asked(settings(), time, election, prefix_from(7, "!nextmayor")).0
}

#[test]
fn the_time_until_voting_opens_shows_in_the_game_and_on_discord() {
    for asks in from_both("!nextmayor") {
        let (line, _) = asked(settings(), YEAR_534_OPENS - 7_800, ELECTION, asks);
        assert!(
            line.starts_with("Voting for the next mayor opens in 2h 10m."),
            "{line}"
        );
    }
}

#[test]
fn mayor_and_nextmayor_share_one_read_and_its_answer() {
    let (mut core, start) = core_at(settings(), YEAR_534_OPENS - 7_800);
    let at = |seconds| start + Duration::from_secs(seconds);
    let first = core.handle(prefix_from(1, "!mayor"), start);
    assert_eq!(fetches(&first), [&Fetch::Election]);
    let second = core.handle(prefix_from(2, "!nextmayor"), start);
    assert_eq!(fetches(&second), [] as [&Fetch; 0]);
    let mut actions = core.handle(fetched(Fetch::Election, ELECTION), at(1));
    actions = shown_over_time(&mut core, actions, at(1));
    let lines: Vec<String> = (actions.into_iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) if !line.starts_with("gc Alice") => Some(line),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("gc Mayor Paul with "), "{lines:?}");
    assert!(
        lines[1].starts_with("gc Voting for the next mayor opens in 2h 9m."),
        "{lines:?}"
    );
    let cached = core.handle(prefix_from(3, "!nextmayor"), at(300));
    assert_eq!(fetches(&cached), [] as [&Fetch; 0]);
    let old = core.handle(prefix_from(4, "!nextmayor"), at(301));
    assert_eq!(fetches(&old), [&Fetch::Election]);
}

#[test]
fn nextmayor_says_when_hypixel_does_not_answer() {
    let timeout = Event::Fetched(Fetched {
        fetch: Fetch::Election,
        result: Err("timed out".into()),
    });
    for (label, failure) in [
        ("timeout", timeout),
        ("error", answered(Fetch::Election, 503, "<html>")),
        ("unreadable", fetched(Fetch::Election, "{}")),
    ] {
        let (mut core, now) = core_at(settings(), YEAR_534_OPENS);
        let [typed, _] = from_both("!nextmayor");
        core.handle(typed, now);
        let actions = core.handle(failure, now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(FAILED)],
            "{label}"
        );
    }
}

#[test]
fn each_member_waits_10_seconds_between_two_answers_of_nextmayor() {
    let (mut core, start) = core_at(settings(), YEAR_534_OPENS);
    let mut answers = |second| {
        let now = start + Duration::from_secs(second);
        let mut actions = core.handle(prefix_from(7, "!nextmayor"), now);
        if !fetches(&actions).is_empty() {
            actions.extend(core.handle(fetched(Fetch::Election, ELECTION), now));
        }
        super::lookups::answers(&mut core, actions, now).len()
    };
    assert_eq!([answers(0), answers(9), answers(15)], [1, 0, 1]);
}

// The captured election with these candidates.
pub(super) fn with_candidates(candidates: serde_json::Value) -> String {
    let mut json: serde_json::Value = serde_json::from_str(OPEN_ELECTION).unwrap();
    json["current"]["candidates"] = candidates;
    json.to_string()
}

fn candidates(votes: &[(&str, serde_json::Value)]) -> String {
    let candidates = (votes.iter())
        .map(|(name, votes)| serde_json::json!({"name": name, "perks": [], "votes": votes}));
    with_candidates(candidates.collect())
}

// The captured election. Beside the sentence on Derpy, the last candidate does not fit.
const LEADER: &str = "Cole leads with 67% (Prospection, Mining XP Buff, Mining Fiesta, and Molten \
                      Forge), Diaz 16% (minister with Stock Exchange), Aatrox 13%, Diana 2%";

#[test]
fn the_candidates_show_in_the_order_of_their_votes_with_the_end_of_the_vote() {
    for asks in from_both("!nextmayor") {
        let (line, _) = asked(settings(), YEAR_534_ENDS - 309_600, OPEN_ELECTION, asks);
        assert!(
            line.starts_with(&format!("{LEADER}, voting ends in 3d 14h.")),
            "{line}"
        );
    }
}

#[test]
fn without_votes_the_candidates_show_in_the_order_of_hypixel() {
    use serde_json::Value;
    for votes in [Value::Null, 0.into()] {
        let election = candidates(&[
            ("Aatrox", votes.clone()),
            ("Marina", votes.clone()),
            ("Paul", votes),
        ]);
        for asks in from_both("!nextmayor") {
            let (line, _) = asked(settings(), YEAR_534_ENDS - 309_600, &election, asks);
            assert!(
                line.starts_with(
                    "The candidates are Aatrox, Marina, and Paul, voting ends in 3d 14h."
                ),
                "{line}"
            );
        }
    }
}

#[test]
fn a_candidate_that_does_not_fit_stays_out_and_its_votes_still_count() {
    let long = "B".repeat(118);
    let names = [("Cole", 50), (&long, 30), ("Paul", 20)];
    let election = candidates(&names.map(|(name, votes)| (name, votes.into())));
    let line = line_at(YEAR_534_ENDS - 309_600, &election);
    assert!(
        line.starts_with(&format!(
            "Cole leads with 50%, {long} 30%, voting ends in 3d 14h."
        )),
        "{line}"
    );
}

#[test]
fn a_vote_without_candidates_opens_soon() {
    let mut json: serde_json::Value = serde_json::from_str(OPEN_ELECTION).unwrap();
    json["current"]["candidates"] = serde_json::json!([]);
    let line = line_at(YEAR_534_OPENS, &json.to_string());
    assert!(
        line.starts_with("Voting for the next mayor opens soon."),
        "{line}"
    );
}

// Hypixel's answer can be old, so it can disagree with the calendar for some minutes.
#[test]
fn the_answer_of_hypixel_decides_if_voting_is_open() {
    let line = line_at(YEAR_534_OPENS, ELECTION);
    assert!(
        line.starts_with("Voting for the next mayor opens soon."),
        "{line}"
    );
    let line = line_at(YEAR_534_ENDS, OPEN_ELECTION);
    assert!(line.starts_with(&format!("{LEADER}, Marina 2%.")), "{line}");
    let without_votes = candidates(&[("Aatrox", 0.into()), ("Paul", 0.into())]);
    let line = line_at(YEAR_534_ENDS, &without_votes);
    assert!(
        line.starts_with("The candidates are Aatrox and Paul."),
        "{line}"
    );
}

// Year 536 starts at 1799099700, year 544 at 1802670900, and year 560 at 1809813300.
const YEAR_536_OPENS: u64 = 1_799_316_900;
pub(super) const YEAR_536_ENDS: u64 = 1_799_651_700;
const YEAR_544_OPENS: u64 = 1_802_888_100;
const YEAR_552_OPENS: u64 = 1_806_459_300;
const YEAR_560_OPENS: u64 = 1_810_030_500;

#[test]
fn the_calendar_gives_the_opening_and_the_end_of_each_vote() {
    let year_534_starts = 1_798_206_900;
    let year_533_ends = 1_798_312_500;
    let (closed, open) = ("Voting for the next mayor opens in", "voting ends in");
    for (label, time, election, expected) in [
        (
            "before it opens",
            YEAR_534_OPENS - 1,
            ELECTION,
            format!("{closed} 1s."),
        ),
        (
            "it opens",
            YEAR_534_OPENS,
            OPEN_ELECTION,
            format!("{open} 3d 21h."),
        ),
        (
            "the last second of the year",
            year_534_starts - 1,
            OPEN_ELECTION,
            format!("{open} 1d 5h."),
        ),
        (
            "the next year",
            year_534_starts,
            OPEN_ELECTION,
            format!("{open} 1d 5h."),
        ),
        (
            "before it ends",
            year_533_ends - 1,
            OPEN_ELECTION,
            format!("{open} 1s."),
        ),
        (
            "it ends",
            year_533_ends,
            ELECTION,
            format!("{closed} 1d 7h."),
        ),
    ] {
        let line = line_at(time, election);
        assert!(line.contains(&expected), "{label}: {line}");
    }
}

#[test]
fn the_line_ends_with_the_next_special_candidate_but_not_while_one_runs() {
    for (label, time, election, expected) in [
        (
            "before Derpy",
            YEAR_534_OPENS - 7_800,
            ELECTION,
            Some("Derpy is up for election in 10d 10h."),
        ),
        (
            "the second before",
            YEAR_536_OPENS - 1,
            ELECTION,
            Some("Derpy is up for election in 1s."),
        ),
        ("Derpy runs", YEAR_536_OPENS, OPEN_ELECTION, None),
        (
            "Derpy runs, but not yet for Hypixel",
            YEAR_536_OPENS,
            ELECTION,
            None,
        ),
        ("the last second", YEAR_536_ENDS - 1, OPEN_ELECTION, None),
        (
            "after Derpy",
            YEAR_536_ENDS,
            ELECTION,
            Some("Jerry is up for election in 37d 11h."),
        ),
        ("Jerry runs", YEAR_544_OPENS, OPEN_ELECTION, None),
        (
            "the year of Scorpius",
            YEAR_552_OPENS,
            OPEN_ELECTION,
            Some("Derpy is up for election in 41d 8h."),
        ),
        ("Derpy again", YEAR_560_OPENS, OPEN_ELECTION, None),
    ] {
        let line = line_at(time, election);
        match expected {
            Some(expected) => assert!(line.ends_with(&format!(". {expected}")), "{label}: {line}"),
            None => assert!(!line.contains("up for election"), "{label}: {line}"),
        }
    }
}

#[test]
fn the_bridge_channel_shows_the_leader_in_bold_and_live_times() {
    let ending = YEAR_534_ENDS - 309_600;
    let without_votes = candidates(&[("Aatrox", 0.into()), ("Paul_1", 0.into())]);
    let derpy = "\nDerpy is up for election <t:1799316900:R>.";
    for (time, election, line, post) in [
        (
            ending,
            OPEN_ELECTION,
            format!("{LEADER}, voting ends in 3d 14h. Derpy is up for election in 10d 1h."),
            "**Cole** leads with 67% and brings Prospection, Mining XP Buff, Mining Fiesta, and Molten \
             Forge\nDiaz 16%, would be minister with Stock Exchange\nAatrox 13%, Diana 2%, Marina \
             2%\nVoting ends <t:1798758900:R>",
        ),
        (
            ending,
            &without_votes,
            "The candidates are Aatrox and Paul_1, voting ends in 3d 14h. Derpy is up for election \
             in 10d 1h."
                .into(),
            "The candidates are Aatrox and Paul\\_1, voting ends <t:1798758900:R>.",
        ),
        (
            YEAR_534_OPENS - 7_800,
            ELECTION,
            "Voting for the next mayor opens in 2h 10m. Derpy is up for election in 10d 10h.".into(),
            "Voting for the next mayor opens <t:1798424100:R>.",
        ),
        (
            YEAR_534_OPENS,
            ELECTION,
            "Voting for the next mayor opens soon. Derpy is up for election in 10d 8h.".into(),
            "Voting for the next mayor opens soon.",
        ),
    ] {
        for asks in from_both("!nextmayor") {
            let shown = asked(settings(), time, election, asks);
            assert_eq!(shown, (line.clone(), format!("{post}{derpy}")));
        }
    }
}

// The rules in formats_default.json of shrimple-guild/pridge at commit 480d447 that come closest.
#[test]
fn pridge_shows_each_line_as_it_is() {
    let rules = [
        r"^(Jerry|Derpy|Scorpius) in (.+)\.$",
        r"^(.+) is in (.+)\.$",
        r"^(.+): (.+)$",
    ]
    .map(|rule| regex::Regex::new(rule).unwrap());
    assert!(rules[0].is_match("Derpy in 10d 1h."));
    let without_votes = candidates(&[("Aatrox", 0.into()), ("Paul", 0.into())]);
    for time in [YEAR_534_OPENS - 7_800, YEAR_534_OPENS, YEAR_536_OPENS] {
        for election in [ELECTION, OPEN_ELECTION, &without_votes] {
            let line = line_at(time, election);
            for rule in &rules {
                assert!(!rule.is_match(&line), "{rule}: {line}");
            }
        }
    }
}

// A line of 211 characters and its ending against a repeat take 251 of the 252 bytes after "gc ", and
// one of 212 takes 253.
#[test]
fn without_votes_the_longest_line_that_fits_shows_every_candidate() {
    let end = "voting ends in 3d 14h. Derpy is up for election in 10d 1h.";
    let fits = "B".repeat(114);
    let too_long = "B".repeat(115);
    for (name, expected) in [
        (
            &fits,
            format!("The candidates are Aatrox, {fits}, and Paul, {end}"),
        ),
        (
            &too_long,
            format!("The candidates are Aatrox and {too_long}, {end}"),
        ),
    ] {
        let names = ["Aatrox", name, "Paul"];
        let election = candidates(&names.map(|name| (name, 0.into())));
        assert_eq!(line_at(YEAR_534_ENDS - 309_600, &election), expected);
    }
}
