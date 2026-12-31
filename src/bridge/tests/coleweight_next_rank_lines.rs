use super::auto_ranks::{guild, profile, rule};
use super::coleweight_next_ranks::{alex, leaderboard, one_profile};
use super::coleweight_ranks::with_coleweight;
use super::lookups::profiles;
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild};
use super::next_ranks::{member_start, start};
use super::purge::LONG_AGO;
use super::*;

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
