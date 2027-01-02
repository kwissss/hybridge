// The daily run of automatic ranks, when ninjune.dev answers that it has no Coleweight for a member.
use super::auto_rank_runs::{MISSED, read, read_list, skipped};
use super::auto_ranks::{list_with_dave, rule};
use super::coleweight::{GOOD, asked, coleweight, has_none};
use super::coleweight_ranks::{
    HOUR, alerts, answer_reads, big_guild_run, member_elite_officer, no_coleweight, placed,
    promotions, running, unchecked,
};
use super::lookups::answered;
use super::rank_grace_rules::elite_asks_for;
use super::rank_graces::{DAY, Guild, Read, answer, carl_at, carls_grace, graces, none, written};
use super::*;
use Read::{Fails, Hidden, NoColeweight, Place};

const NOBODY: [&str; 0] = [];

// When the last answer of the last run came, which is 3 seconds before its end. The first run
// starts at 2.
fn last_answer(guild: &Guild) -> u64 {
    2 + (guild.now - guild.first).as_secs() - 3
}

fn silent() -> Vec<&'static Action> {
    vec![]
}

#[test]
fn a_member_without_a_coleweight_stays_at_their_rank_without_a_grace_period() {
    for held_before in [true, false] {
        let mut guild = Guild::new(member_elite_officer());
        if held_before {
            guild.run(0, &carl_at(Place(1_000)));
        }
        let ran = guild.run(held_before.into(), &carl_at(NoColeweight));
        assert_eq!(graces(&ran), none(), "{held_before}");
        assert_eq!(promotions(&ran), NOBODY, "{held_before}");
        assert_eq!(
            alerts(&ran),
            [&no_coleweight("Carl", last_answer(&guild))],
            "{held_before}"
        );
    }
}

#[test]
fn a_member_without_a_coleweight_gets_no_promotion() {
    // Elite asks for no place, and both members meet it.
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        placed("Officer", 100),
    ];
    let (mut core, now, listed) = running(rules);
    let (_, _, all) = answer_reads(&mut core, listed, now, |uuid| match uuid {
        BOB => has_none(BOB),
        uuid => fetched(coleweight(uuid), GOOD),
    });
    assert_eq!(promotions(&all), ["Alex Elite"]);
}

#[test]
fn an_answer_without_a_coleweight_after_seven_days_makes_the_demotion_wait() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_001)));
    assert_eq!(promotions(&guild.run(7, &carl_at(NoColeweight))), NOBODY);
    let ran = guild.run(8, &carl_at(Place(5_001)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

// A run takes the places of the last day, and /nextrank can read one of them again in between.
#[test]
fn nextrank_without_a_coleweight_keeps_the_place_that_the_bridge_knows() {
    // The run after the new rules starts half a day after the first one.
    let hidden = GracePeriod {
        place: 4_000,
        ..carls_grace(43_202 + 604_800, None)
    };
    for (read, expected) in [(NoColeweight, none()), (Hidden, written(hidden))] {
        let mut guild = Guild::new(member_elite_officer());
        guild.run(0, &[]);
        let later = guild.first + HOUR;
        let shown = guild.core.handle(next_ranks::asked("Carl"), later);
        assert_eq!(asked(&shown), [coleweight(CARL)]);
        guild.core.handle(answer(CARL, &carl_at(read)), later);
        let confirmed = elite_asks_for(&mut guild, &["off", "off", "off", "4000"]);
        let ran = guild.run_on(guild.first, confirmed, &[]);
        assert_eq!(asked(&ran), []);
        assert_eq!(graces(&ran), expected);
    }
}

#[test]
fn a_run_names_members_without_a_coleweight_apart_from_failed_reads() {
    let (mut core, now, listed) = running(member_elite_officer());
    let (_, _, all) = answer_reads(&mut core, listed, now, |uuid| match uuid {
        BOB => answered(coleweight(BOB), 502, ""),
        CARL => has_none(CARL),
        uuid => fetched(coleweight(uuid), GOOD),
    });
    assert_eq!(
        alerts(&all),
        [&unchecked("Bob", 16), &no_coleweight("Carl", 16)]
    );
}

#[test]
fn a_later_run_names_only_members_whom_no_alert_named() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(NoColeweight));
    let second = guild.run(1, &carl_at(NoColeweight));
    assert_eq!(alerts(&second), silent());
    let both = [(CARL, NoColeweight), (BOB, NoColeweight)];
    assert_eq!(
        alerts(&guild.run(2, &both)),
        [&no_coleweight("Bob", last_answer(&guild))]
    );
    assert_eq!(alerts(&guild.run(3, &both)), silent());
}

// The alert names ten of them and counts the other two.
#[test]
fn a_member_whom_the_alert_only_counted_is_not_named_by_the_next_run() {
    let twelve = [
        "Lucy", "Kate", "Jack", "Iris", "Hugo", "Gwen", "Finn", "Emma", "Dora", "Cody", "Beth",
        "Adam",
    ];
    let (mut core, now, all) = big_guild_run(&twelve, has_none);
    let named = "Adam, Beth, Cody, Dora, Emma, Finn, Gwen, Hugo, Iris, Jack, and 2 more";
    assert!(all.contains(&no_coleweight(named, 32)), "{all:?}");
    let start = now + DAY + HOUR;
    let started = core.handle(Event::Tick, start);
    let list = name_changes::members_with_dots(&twelve, false);
    let (later, listed) = read_list(&mut core, started, start, list);
    let (_, players, all) = answer_reads(&mut core, listed, later, has_none);
    assert_eq!(players.len(), 12);
    assert_eq!(alerts(&all), silent());
}

#[test]
fn a_failed_read_does_not_make_a_later_run_name_the_member_again() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(NoColeweight));
    let failed = guild.run(1, &carl_at(Fails));
    assert_eq!(alerts(&failed), [&unchecked("Carl", last_answer(&guild))]);
    let after = guild.run(2, &carl_at(NoColeweight));
    assert_eq!(alerts(&after), silent());
}

#[test]
fn a_later_outage_still_posts_its_alert() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(NoColeweight));
    let outage = [(CARL, NoColeweight), (BOB, Fails)];
    assert_eq!(
        alerts(&guild.run(1, &outage)),
        [&unchecked("Bob", last_answer(&guild))]
    );
}

#[test]
fn a_run_names_a_member_again_after_a_good_read_a_hidden_api_or_a_rank_without_a_rule() {
    let rules = || vec![rule("Member", None, None, None), placed("Elite", 5_000)];
    for (label, rank, read) in [
        ("a good read", "Elite", Place(1_000)),
        ("a hidden API", "Elite", Hidden),
        ("a rank without a rule", "Officer", NoColeweight),
    ] {
        let mut guild = Guild::new(rules());
        let first = guild.run(0, &carl_at(NoColeweight));
        assert_eq!(
            alerts(&first),
            [&no_coleweight("Carl", last_answer(&guild))],
            "{label}"
        );
        guild.carl = rank;
        guild.run(1, &carl_at(read));
        guild.carl = "Elite";
        let back = guild.run(2, &carl_at(NoColeweight));
        assert_eq!(
            alerts(&back),
            [&no_coleweight("Carl", last_answer(&guild))],
            "{label}"
        );
    }
}

#[test]
fn a_run_names_a_member_again_who_left_and_came_back() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(NoColeweight));
    guild.line("[MVP] Carl left the guild!");
    guild.carl = "not listed";
    guild.run(1, &[]);
    guild.carl = "Member";
    guild.line("[MVP] Carl joined the guild!");
    let name = format!(r#"{{"id":"{CARL}","name":"Carl"}}"#);
    let found = fetched(Fetch::UuidOfName("carl".into()), &name);
    guild.core.handle(found, guild.now);
    let back = guild.run(2, &carl_at(NoColeweight));
    assert!(
        back.contains(&no_coleweight("Carl", last_answer(&guild))),
        "{back:?}"
    );
}

// Mojang doesn't answer about Dave, so the second run reads no place and comes again in an hour.
#[test]
fn a_run_that_missed_data_names_nobody_and_forgets_nobody() {
    let without = |members: &'static [PlayerUuid]| {
        move |uuid| match members.contains(&uuid) {
            true => has_none(uuid),
            false => fetched(coleweight(uuid), GOOD),
        }
    };
    let (mut core, now, listed) = running(member_elite_officer());
    answer_reads(&mut core, listed, now, without(&[CARL]));
    let second = now + DAY;
    let started = core.handle(Event::Tick, second);
    let (later, _) = read_list(&mut core, started, second, list_with_dave());
    let dave = Fetch::UuidOfName("dave".into());
    let missed = core.handle(answered(dave, 500, ""), later + Duration::from_secs(6));
    assert_eq!(alerts(&missed), [&skipped(&MISSED, 86_422)]);
    let third = second + HOUR;
    let started = core.handle(Event::Tick, third);
    let (later, listed) = read(&mut core, started, third);
    let (_, _, all) = answer_reads(&mut core, listed, later, without(&[BOB, CARL]));
    assert_eq!(alerts(&all), [&no_coleweight("Bob", 90_022)]);
}
