use super::auto_ranks::rule;
use super::coleweight_ranks::placed;
use super::next_ranks::{answer_card, asked, member_start, with_guild_data};
use super::rank_graces::{carls_grace, demoting};
use super::*;

// Carl is Elite, whose place he lost, and this rank is above. The core is asked 8 seconds after
// the wall clock.
fn guild(officer: RankRule, until: u64) -> (Core, Instant) {
    let rules = vec![member_start(), placed("Elite", 5_000), officer];
    let (settings, kept) = demoting(rules);
    with_guild_data((
        settings,
        Kept {
            ranks_adopted: true,
            given_ranks: vec![GivenRank {
                uuid: CARL,
                rank: "Elite".into(),
            }],
            grace_periods: vec![carls_grace(until, None)],
            last_rank_run: Some(wall(0)),
            last_guild_data_read: None,
            ..kept
        },
    ))
}

// The guild line and the card for !nextrank and /nextrank about Carl.
fn both(officer: &RankRule, until: u64, demoted: bool) -> (String, String) {
    let ask = |event: Event| {
        let (mut core, now) = guild(officer.clone(), until);
        if demoted {
            core.handle(line("[MVP] Carl was demoted from Officer to Elite"), now);
        }
        let actions = core.handle(event, now);
        (core, now, actions)
    };
    let (mut core, now, typed) = ask(line("Guild > [MVP] Carl [Elite]: !nextrank"));
    let mut sent = sends_over_time(&mut core, typed, now);
    sent.retain(|action| !matches!(action, Action::SendInGame(line) if line.starts_with("g ")));
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let line = line.strip_prefix("gc ").unwrap().to_string();
    let (_, _, slash) = ask(asked("Carl"));
    (line, card_text(&answer_card(slash)))
}

#[test]
fn nextrank_shows_a_running_grace_period_with_the_time_left() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, card) = both(&officer, 561_608, false);
    assert_eq!(
        line,
        "Carl's next rank is Officer, with 231 of 300 days in the guild. Without a coleweight place in the top 5,000, they lose Elite in 6d 12h."
    );
    assert_eq!(
        card,
        "Carl's next rank is Officer.\n\
         231 of 300 days in the guild\n\
         Without a coleweight place in the top 5,000, they lose Elite <t:1700561608:R>."
    );
}

#[test]
fn after_the_period_nextrank_names_the_next_run() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, card) = both(&officer, 1, false);
    let loss =
        "Without a coleweight place in the top 5,000, they lose Elite with the next daily run.";
    assert!(line.ends_with(loss), "{line}");
    assert!(card.ends_with(loss), "{card}");
}

#[test]
fn a_member_without_a_higher_rank_sees_the_grace_period_too() {
    // No rule gives Officer without a condition.
    let officer = rule("Officer", None, None, None);
    let (line, card) = both(&officer, 561_608, false);
    let none = "Carl has the rank Elite, and automatic ranks give no higher one.";
    assert_eq!(
        line,
        format!("{none} Without a coleweight place in the top 5,000, they lose Elite in 6d 12h.")
    );
    assert_eq!(
        card,
        format!(
            "{none}\nWithout a coleweight place in the top 5,000, they lose Elite <t:1700561608:R>."
        )
    );
}

#[test]
fn a_member_whom_the_check_promotes_loses_nothing() {
    let officer = rule("Officer", None, Some(200), None);
    let (line, _) = both(&officer, 561_608, false);
    assert_eq!(
        line,
        "Carl's next rank is Officer, with 231 of 200 days in the guild. They get Officer now."
    );
}

// A demotion by hand ended the period.
#[test]
fn a_member_whose_period_ended_sees_none() {
    let officer = rule("Officer", None, Some(300), None);
    let (line, _) = both(&officer, 561_608, true);
    assert_eq!(
        line,
        "Carl was demoted, so the officers decide on their next rank."
    );
}
