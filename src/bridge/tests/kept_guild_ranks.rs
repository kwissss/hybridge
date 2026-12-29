// The ladder while no member holds one of its ranks. The member list does not name such a rank, and
// after a start the bridge has no guild data, so the ranks come from the last read, which the
// store keeps.
use super::auto_rank_runs::{logged_in_with, on, read_list};
use super::auto_ranks::{guild, profile, rule};
use super::coleweight::at_place;
use super::coleweight_ranks::{answer_reads, placed, promotions};
use super::game_lines::GUILD_MASTER;
use super::members_page::{BRIDGE_ACCOUNT, card_reads_guild, fetches};
use super::next_rank_promotions::{answered, check, failed, outcome};
use super::next_ranks::{asked, member_start, start};
use super::rank_graces::Read::{self, Hidden, Place};
use super::rank_graces::{Guild, answer, demoting, graces, list_with};
use super::restarts::Folder;
use super::*;
use crate::store::Store;

const GUILD: Fetch = Fetch::Guild(BRIDGE_ACCOUNT);
const NOBODY: [&str; 0] = [];

fn names(ranks: &[&str]) -> NamedRanks {
    NamedRanks {
        guild: "Quiet Harbor Lanterns".into(),
        ranks: ranks.iter().map(|&rank| rank.into()).collect(),
    }
}

pub(super) fn all_three() -> NamedRanks {
    names(&["Officer", "Elite", "Member"])
}

// The guild data with these ranks, highest first.
fn guild_named(name: &str, ranks: &[&str]) -> Event {
    let ranks: Vec<String> = (ranks.iter().rev().enumerate())
        .map(|(priority, rank)| format!(r#"{{"name":"{rank}","priority":{priority}}}"#))
        .collect();
    let named = format!(
        r#""guild":{{"name":"{name}","ranks":[{}],"#,
        ranks.join(",")
    );
    fetched(GUILD, &guild().replacen(r#""guild":{"#, &named, 1))
}

fn guild_with_ranks() -> Event {
    guild_named("Quiet Harbor Lanterns", &["Officer", "Elite", "Member"])
}

// The list names every rank but Elite.
fn nobody_is_elite() -> Vec<Event> {
    list_with("Officer", "Member")
}

pub(super) fn with_ranks(
    (settings, kept): (Settings, Kept),
    guild_ranks: NamedRanks,
) -> (Settings, Kept) {
    (
        settings,
        Kept {
            guild_ranks,
            ..kept
        },
    )
}

fn saved(actions: &[Action]) -> Vec<&NamedRanks> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::GuildRanks(named)) => Some(named),
            _ => None,
        })
        .collect()
}

// Steve is an officer in the first member list, and his place is not in the top 100 anymore for 7
// days. The ranks that the lines of the last run give.
fn steve_falls(rules: Vec<RankRule>, known: NamedRanks, read: Read) -> Vec<String> {
    let mut guild = Guild::with(with_ranks(demoting(rules), known), "Officer", "Member");
    let reads = [(STEVE, read), (CARL, Place(17_745))];
    assert_eq!(graces(&guild.run(0, &reads)).len(), 1);
    let ran = guild.run(7, &reads);
    promotions(&ran).into_iter().map(String::from).collect()
}

fn ladder() -> Vec<RankRule> {
    vec![
        member_start(),
        placed("Elite", 5_000),
        placed("Officer", 100),
    ]
}

#[test]
fn the_ranks_of_a_guild_read_survive_a_restart_and_a_second_read_of_them_saves_nothing() {
    let folder = Folder::new("guild-ranks");
    let database = folder.0.join("hybridge.db");
    let (mut core, now, _) = logged_in_with(start(ladder()), &GUILD_MASTER, nobody_is_elite());
    let read = card_reads_guild(&mut core, guild_with_ranks(), now);
    assert_eq!(saved(&read), [&all_three()]);
    let store = Store::open(&database).unwrap();
    for action in &read {
        if let Action::Save(part) = action {
            store.save(part, wall(2)).unwrap();
        }
    }
    drop(store);
    let stored = Store::open(&database).unwrap().kept(wall(2)).unwrap();
    assert_eq!(stored.guild_ranks, all_three());
    let known = with_ranks(start(ladder()), stored.guild_ranks);
    let (mut core, now, _) = logged_in_with(known, &GUILD_MASTER, nobody_is_elite());
    let read = card_reads_guild(&mut core, guild_with_ranks(), now);
    assert_eq!(saved(&read), Vec::<&NamedRanks>::new());
}

#[test]
fn after_a_restart_a_demotion_does_not_skip_a_rank_that_nobody_holds() {
    for (read, to) in [
        (Place(3_000), "Steve Elite"),
        (Hidden, "Steve Elite"),
        (Place(5_001), "Steve Member"),
    ] {
        assert_eq!(steve_falls(ladder(), all_three(), read), [to]);
    }
}

#[test]
fn after_a_restart_the_run_gives_a_rank_that_nobody_holds() {
    let rules = vec![member_start(), rule("Elite", None, Some(200), None)];
    let known = with_ranks(on(rules), all_three());
    let (mut core, now, started) = logged_in_with(known, &GUILD_MASTER, nobody_is_elite());
    let (later, listed) = read_list(&mut core, started, now, nobody_is_elite());
    let (_, _, ran) = answer_reads(&mut core, listed, later, |uuid| answer(uuid, &[]));
    assert_eq!(promotions(&ran), ["Alex Elite", "Bob Elite", "Carl Elite"]);
}

// The account moved while the bridge was off, so no line of the game told of it.
#[test]
fn the_ranks_of_another_guild_do_not_count_and_leave_the_store() {
    let old = NamedRanks {
        guild: "Lunar Foxes".into(),
        ..names(&["Officer", "Captain", "Member"])
    };
    let known = with_ranks(start(ladder()), old);
    let (mut core, now, listed) = logged_in_with(known, &GUILD_MASTER, nobody_is_elite());
    assert_eq!(saved(&listed), [&NamedRanks::default()]);
    let stale = guild_named("Lunar Foxes", &["Officer", "Captain", "Member"]);
    let read = card_reads_guild(&mut core, stale, now);
    assert_eq!(saved(&read), Vec::<&NamedRanks>::new());
}

// A database from before the ranks were kept has none.
#[test]
fn while_the_ranks_are_not_known_no_demotion_can_skip_one() {
    let none = NamedRanks::default;
    for read in [Place(3_000), Hidden] {
        assert_eq!(steve_falls(ladder(), none(), read), NOBODY);
    }
    // Elite asks for a better place than his.
    assert_eq!(
        steve_falls(ladder(), none(), Place(5_001)),
        ["Steve Member"]
    );
}

#[test]
fn a_demotion_that_waits_for_the_ranks_goes_out_after_a_guild_read() {
    let mut guild = Guild::with(demoting(ladder()), "Officer", "Member");
    let reads = [(STEVE, Place(3_000)), (CARL, Place(17_745))];
    guild.run(0, &reads);
    assert_eq!(promotions(&guild.run(7, &reads)), NOBODY);
    card_reads_guild(&mut guild.core, guild_with_ranks(), guild.now);
    assert_eq!(promotions(&guild.run(8, &reads)), ["Steve Elite"]);
}

#[test]
fn a_rank_that_the_guild_does_not_have_holds_up_no_demotion() {
    let known = names(&["Officer", "Member"]);
    for read in [Place(3_000), Hidden] {
        assert_eq!(steve_falls(ladder(), known.clone(), read), ["Steve Member"]);
    }
}

// Alex has level 200, 231 days in the guild, and place 5,000.
fn alexs(fetch: &Fetch) -> Event {
    match fetch {
        Fetch::Guild(_) => guild_with_ranks(),
        Fetch::Coleweight(_) => fetched(fetch.clone(), &at_place(5_000)),
        _ => fetched(fetch.clone(), &profile(ALEX, 20_000)),
    }
}

fn level_ladder() -> Vec<RankRule> {
    vec![member_start(), rule("Elite", None, None, Some(200))]
}

#[test]
fn nextrank_knows_a_rank_that_nobody_holds_after_a_restart() {
    let known = with_ranks(start(level_ladder()), all_three());
    let (mut core, now, _) = logged_in_with(known, &GUILD_MASTER, nobody_is_elite());
    let checked = check(&mut core, asked("Alex"), &alexs, now);
    assert_eq!(fetches(&checked), [&Fetch::Profiles(ALEX)]);
    let gives = (
        Some("They get Elite now.".into()),
        vec!["Alex Elite".into()],
    );
    assert_eq!(outcome(&mut core, checked, now), gives);
}

#[test]
fn nextrank_reads_the_guild_first_while_the_ranks_are_not_known() {
    let level = level_ladder();
    let experience = vec![member_start(), rule("Elite", Some(60_000), None, None)];
    let officer = vec![
        member_start(),
        rule("Officer", None, Some(300), None),
        rule("Elite", None, None, Some(200)),
    ];
    for (rules, reads) in [
        (level, vec![GUILD, Fetch::Profiles(ALEX)]),
        (experience, vec![GUILD]),
        (officer, vec![GUILD, Fetch::Profiles(ALEX)]),
    ] {
        let (mut core, now, _) = logged_in_with(start(rules), &GUILD_MASTER, nobody_is_elite());
        let checked = check(&mut core, asked("Alex"), &alexs, now);
        assert_eq!(fetches(&checked), Vec::from_iter(&reads));
        assert!(answered(&checked).starts_with("Alex's next rank is Elite."));
        let gives = (
            Some("They get Elite now.".into()),
            vec!["Alex Elite".into()],
        );
        assert_eq!(outcome(&mut core, checked, now), gives);
    }
}

#[test]
fn nextrank_reads_no_guild_when_every_rank_of_the_rules_has_its_place() {
    let rules = vec![member_start(), rule("Officer", None, Some(300), None)];
    let (mut core, now, _) = logged_in_with(start(rules), &GUILD_MASTER, nobody_is_elite());
    let checked = check(&mut core, asked("Steve"), &alexs, now);
    assert_eq!(fetches(&checked), Vec::<&Fetch>::new());
    let top = "Steve has the rank Officer, and automatic ranks give no higher one.";
    assert_eq!(answered(&checked), top);
}

#[test]
fn nextrank_does_not_say_that_no_rank_is_higher_while_the_ranks_are_not_known() {
    let (mut core, now, _) =
        logged_in_with(start(level_ladder()), &GUILD_MASTER, nobody_is_elite());
    let unread = "Hybridge couldn't read the guild's ranks, so Alex's next rank isn't known. Try \
                  again in 5 minutes.";
    let checked = check(&mut core, asked("Alex"), &failed, now);
    assert_eq!(fetches(&checked), [&GUILD]);
    assert_eq!(answered(&checked), unread);
    // The pause after the failed read.
    let later = now + Duration::from_secs(299);
    let checked = check(&mut core, asked("Alex"), &alexs, later);
    assert_eq!(fetches(&checked), Vec::<&Fetch>::new());
    assert_eq!(answered(&checked), unread);
    let later = now + Duration::from_secs(310);
    let checked = check(&mut core, asked("Alex"), &alexs, later);
    assert!(answered(&checked).starts_with("Alex's next rank is Elite."));

    let (settings, kept) = start(level_ladder());
    let no_key = (settings.with_lookups(false), kept);
    let (mut core, now, _) = logged_in_with(no_key, &GUILD_MASTER, nobody_is_elite());
    let checked = check(&mut core, asked("Alex"), &alexs, now);
    assert_eq!(fetches(&checked), Vec::<&Fetch>::new());
    assert_eq!(
        answered(&checked),
        "Nobody holds Elite, so Hybridge can't tell if it's Alex's next rank. Ask an officer."
    );
}
