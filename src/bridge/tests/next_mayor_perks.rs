// The perks in the answer of `!nextmayor`. The elections are written by hand.
use serde_json::{Value, json};

use super::live_answers::from_both;
use super::next_mayor::{YEAR_536_ENDS, asked, with_candidates};
use super::*;

// Two days and four hours before the end of a vote with a special candidate, so no sentence about a
// later one follows.
const TIME: u64 = YEAR_536_ENDS - 187_200;
const MINISTER: bool = true;

fn perk(name: &str, minister: bool) -> Value {
    json!({"name": name, "description": "Text.", "minister": minister})
}

fn candidate(name: &str, votes: u64, perks: &[Value]) -> Value {
    json!({"name": name, "votes": votes, "perks": perks})
}

fn cole() -> Value {
    let perks = [
        perk("Mining Fiesta", MINISTER),
        perk("Molten Forge", !MINISTER),
    ];
    candidate("Cole", 45, &perks)
}

fn diaz() -> Value {
    let perks = [
        perk("Volume Trading", !MINISTER),
        perk("Shopping Spree", MINISTER),
    ];
    candidate("Diaz", 20, &perks)
}

fn others() -> [Value; 3] {
    [("Paul", 12), ("Foxy", 8), ("Marina", 15)]
        .map(|(name, votes)| candidate(name, votes, &[perk("Unshown", MINISTER)]))
}

fn shown(candidates: &[Value]) -> (String, String) {
    let election = with_candidates(candidates.into());
    let [in_game, on_discord] =
        from_both("!nextmayor").map(|asks| asked(settings(), TIME, &election, asks));
    assert_eq!(in_game, on_discord);
    in_game
}

#[test]
fn the_leader_shows_all_perks_and_the_second_the_one_as_minister() {
    let [paul, foxy, marina] = others();
    let (line, post) = shown(&[paul, diaz(), foxy, cole(), marina]);
    assert_eq!(
        line,
        "Cole leads with 45% (Mining Fiesta and Molten Forge), Diaz 20% (minister with Shopping \
         Spree), Marina 15%, Paul 12%, Foxy 8%, voting ends in 2d 4h."
    );
    assert_eq!(
        post,
        "**Cole** leads with 45% and brings Mining Fiesta and Molten Forge\n\
         Diaz 20%, would be minister with Shopping Spree\n\
         Marina 15%, Paul 12%, Foxy 8%\n\
         Voting ends <t:1799651700:R>"
    );
}

#[test]
fn an_election_without_a_minister_names_none() {
    let without_flag = |name: &str, votes| {
        let perks = json!([{"name": "Pathfinder", "description": "Text."}]);
        json!({"name": name, "votes": votes, "perks": perks})
    };
    let special = |votes| {
        let perks = [
            perk("TURBO MINIONS!!!", !MINISTER),
            perk("DOUBLE MOBS HP!!!", !MINISTER),
        ];
        candidate("Derpy", votes, &perks)
    };
    let cole_perks = "Mining Fiesta and Molten Forge";
    let derpy_perks = "TURBO MINIONS!!! and DOUBLE MOBS HP!!!";
    for (label, leader, second, first, perks, other) in [
        (
            "special leader",
            special(60),
            diaz(),
            "Derpy leads with 63%",
            derpy_perks,
            "Diaz 21%",
        ),
        (
            "special second",
            cole(),
            special(35),
            "Cole leads with 47%",
            cole_perks,
            "Derpy 37%",
        ),
        (
            "leader without the flag",
            without_flag("Aatrox", 60),
            diaz(),
            "Aatrox leads with 63%",
            "Pathfinder",
            "Diaz 21%",
        ),
        (
            "second without the flag",
            cole(),
            without_flag("Aatrox", 35),
            "Cole leads with 47%",
            cole_perks,
            "Aatrox 37%",
        ),
    ] {
        let marina = candidate("Marina", 15, &[perk("Unshown", MINISTER)]);
        let (line, post) = shown(&[leader, second, marina]);
        let (name, leads) = first.split_once(' ').unwrap();
        assert!(
            line.starts_with(&format!("{first} ({perks}), {other}, Marina 16%,")),
            "{label}: {line}"
        );
        assert!(
            post.starts_with(&format!(
                "**{name}** {leads} and brings {perks}\n{other}, Marina 16%\nVoting ends "
            )),
            "{label}: {post}"
        );
    }
}

#[test]
fn an_election_with_one_candidate_shows_the_leader_alone() {
    let (line, post) = shown(&[cole()]);
    assert_eq!(
        line,
        "Cole leads with 100% (Mining Fiesta and Molten Forge), voting ends in 2d 4h."
    );
    assert_eq!(
        post,
        "**Cole** leads with 100% and brings Mining Fiesta and Molten Forge\nVoting ends <t:1799651700:R>"
    );
}

#[test]
fn a_leader_without_perks_shows_only_the_percentage() {
    let (line, post) = shown(&[candidate("Cole", 45, &[]), diaz()]);
    assert_eq!(line, "Cole leads with 69%, Diaz 31%, voting ends in 2d 4h.");
    assert_eq!(
        post,
        "**Cole** leads with 69%\nDiaz 31%\nVoting ends <t:1799651700:R>"
    );
}

// Pridge shows a line with ": " as a Discord message.
#[test]
fn a_colon_in_the_name_of_a_perk_is_a_dash_in_the_game() {
    let leader = candidate("Cole", 45, &[perk("Mining: Fast_er", MINISTER)]);
    let (line, post) = shown(&[leader]);
    assert_eq!(
        line,
        "Cole leads with 100% (Mining - Fast_er), voting ends in 2d 4h."
    );
    assert!(
        post.starts_with("**Cole** leads with 100% and brings Mining: Fast\\_er\n"),
        "{post}"
    );
}

// The longest line has 211 characters, as in next_mayor.rs.
#[test]
fn a_long_line_loses_the_last_candidates_and_then_the_perks_and_the_bridge_channel_shows_all() {
    let long = |count| "B".repeat(count);
    let end = "voting ends in 2d 4h.";
    let spree = "(minister with Shopping Spree)";
    for (perk_length, name_length, expected) in [
        (
            115,
            4,
            "Cole leads with 50% (PERK), NAME 30% SPREE, Paul 20%, END",
        ),
        (116, 4, "Cole leads with 50% (PERK), NAME 30% SPREE, END"),
        (125, 4, "Cole leads with 50% (PERK), NAME 30% SPREE, END"),
        (126, 4, "Cole leads with 50% (PERK), NAME 30%, END"),
        (156, 4, "Cole leads with 50% (PERK), NAME 30%, END"),
        (157, 4, "Cole leads with 50%, NAME 30%, END"),
        (156, 163, "Cole leads with 50%, NAME 30%, END"),
        (156, 164, "Cole leads with 50%, END"),
        (156, 212, "Cole leads with 50%, END"),
    ] {
        let (perk_name, name) = (long(perk_length), long(name_length));
        let (line, post) = shown(&[
            candidate("Cole", 50, &[perk(&perk_name, MINISTER)]),
            candidate(&name, 30, &[perk("Shopping Spree", MINISTER)]),
            candidate("Paul", 20, &[]),
        ]);
        let expected = (expected.replace("PERK", &perk_name))
            .replace("NAME", &name)
            .replace("SPREE", spree)
            .replace("END", end);
        assert_eq!(line, expected, "{perk_length} {name_length}");
        assert_eq!(
            post,
            format!(
                "**Cole** leads with 50% and brings {perk_name}\n\
                 {name} 30%, would be minister with Shopping Spree\n\
                 Paul 20%\n\
                 Voting ends <t:1799651700:R>"
            )
        );
    }
}
