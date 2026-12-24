use super::auto_rank_runs::read_list;
use super::auto_ranks::{profile, ranked_list, rule};
use super::members_page::fetches;
use super::next_ranks::{answer_card, answered, asked, member_start, start, with_guild_data};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

// What the run of the next day sends for Alex, with these answers for a level that it reads.
fn next_run(core: &mut Core, now: Instant, experience: u64) -> Vec<Action> {
    let due = now + DAY;
    let started = core.handle(Event::Tick, due);
    let (later, mut ended) = read_list(core, started, due, ranked_list());
    let read: Vec<Fetch> = fetches(&ended).into_iter().cloned().collect();
    for fetch in read {
        let Fetch::Profiles(uuid) = fetch else {
            continue;
        };
        let experience = if uuid == ALEX { experience } else { 0 };
        let answer = fetched(Fetch::Profiles(uuid), &profile(uuid, experience));
        ended.extend(core.handle(answer, later));
    }
    (sends_over_time(core, ended, later).into_iter())
        .filter(|sent| matches!(sent, Action::SendInGame(line) if line.contains(" Alex ")))
        .collect()
}

#[test]
fn nextrank_and_the_next_daily_run_agree_on_the_same_member() {
    let level_rule = || vec![member_start(), rule("Elite", None, None, Some(200))];
    // The bridge read this level a moment before, so the next run would still count it.
    let stored = |level| {
        let (settings, kept) = start(level_rule());
        let row = SkyBlockLevel {
            uuid: ALEX,
            level,
            at: wall(30),
        };
        let skyblock_levels = vec![row];
        let kept = Kept {
            skyblock_levels,
            ..kept
        };
        (settings, kept)
    };
    let two = vec![
        member_start(),
        rule("Elite", Some(50_000), None, None),
        rule("Officer", None, Some(200), Some(150)),
    ];
    let cases = [
        ("met", start(level_rule()), 20_000, Some("Elite")),
        ("open", start(level_rule()), 19_999, None),
        ("a level up since", stored(199), 20_000, Some("Elite")),
        ("a level lost since", stored(200), 19_999, None),
        ("both ranks", start(two.clone()), 15_000, Some("Officer")),
        ("one rank", start(two), 14_999, Some("Elite")),
    ];
    for (name, start, experience, rank) in cases {
        let (mut core, now) = with_guild_data(start);
        let card = answer_card(answered(&mut core, asked("Alex"), experience, now));
        let promise = rank.map(|rank| format!("They get {rank} with the next daily run."));
        let text = card_text(&card);
        let said = text.lines().find(|line| line.starts_with("They get "));
        assert_eq!(said, promise.as_deref(), "{name}");
        let line = rank.map(|rank| Action::SendInGame(format!("g setrank Alex {rank}")));
        let sent = next_run(&mut core, now, experience);
        assert_eq!(sent, line.into_iter().collect::<Vec<_>>(), "{name}");
    }
}
