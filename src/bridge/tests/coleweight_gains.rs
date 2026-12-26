use std::sync::LazyLock;

use super::auto_links::mojang;
use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::coleweight::{GOOD, asked, coleweight, hidden};
use super::coleweight_rounds::{
    COSTS, RoundEnd, costs, leaderboards_on, round_with, weighs, weights,
};
use super::coleweight_top::{in_game, on_discord};
use super::restarts::Folder;
use super::soopy::steve_types;
use super::*;
use crate::store::Store;

const DAY: Duration = Duration::from_secs(86_400);
const NO_GAINS: &str =
    "Nobody has a coleweight gain yet. The first ones show after two daily reads.";

// A core whose first round starts at day 0, and the end of its last round.
pub(super) struct Days {
    pub core: Core,
    pub start: Instant,
    pub at: Instant,
    waiting: Vec<Action>,
}

impl Days {
    pub fn new() -> Self {
        Self::with((leaderboards_on(), members(vec![])))
    }

    pub fn with(start: (Settings, Kept)) -> Self {
        let (core, now, waiting) = logged_in(start);
        Self {
            core,
            // The round started with the member list, before the guild info.
            start: now - Duration::from_secs(2),
            at: now,
            waiting,
        }
    }

    // The round of this day, whose cost tables come as these answers.
    pub fn round_with(
        &mut self,
        day: u32,
        tables: [Event; 2],
        answer: impl Fn(PlayerUuid) -> Event,
    ) -> RoundEnd {
        let mut now = self.at;
        let mut actions = std::mem::take(&mut self.waiting);
        if day > 0 {
            now = self.start + DAY * day;
            actions = self.core.handle(Event::Tick, now);
        }
        let end = round_with(&mut self.core, actions, now, tables, answer);
        self.at = end.at;
        end
    }

    pub fn round(&mut self, day: u32, answer: impl Fn(PlayerUuid) -> Event) -> RoundEnd {
        self.round_with(day, [costs(COSTS), costs(COSTS)], answer)
    }

    // The line of a command in the game, after the cooldown of the last one.
    pub fn asks(&mut self, command: &str) -> String {
        self.at += Duration::from_secs(10);
        in_game(&mut self.core, command, self.at)
    }
}

#[test]
fn a_gain_is_the_rise_between_the_daily_reads() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0), (STEVE, 10.0)]));
    assert_eq!(days.asks("!cw week"), NO_GAINS);
    days.round(1, weights(&[(ALEX, 112.5), (STEVE, 10.0), (BOB, 50.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "The top coleweight gain of the last 7 days is 12.5 by Alex in 1 day."
    );
    days.round(2, weights(&[(ALEX, 115.0), (STEVE, 10.0), (BOB, 53.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "The top coleweight gains of the last 7 days are 15 by Alex in 2 days and 3 by Bob in 1 \
         day."
    );
    let at = days.at + Duration::from_secs(10);
    assert_eq!(
        on_discord(&mut days.core, "month", at),
        "**Coleweight top**\nThe guild gained 18 coleweight in the last 30 days.\n\
         #1 **Alex** · 15 in 2 days\n#2 **Bob** · 3 in 1 day\n\
         -# The last daily read was <t:1700172802:R>."
    );
}

#[test]
fn a_member_with_the_whole_period_has_no_mark_and_the_older_days_drop_out() {
    let mut days = Days::new();
    for day in 0..=9 {
        // Bob starts a day after Alex, and gains twice as much.
        let (alex, bob) = (100.0 + f64::from(day), f64::from(day) * 2.0);
        let rows = [(ALEX, alex), (BOB, bob)];
        days.round(day, weights(if day < 1 { &rows[..1] } else { &rows }));
        if day == 7 {
            assert_eq!(
                days.asks("!cw week"),
                "The top coleweight gains of the last 7 days are 12 by Bob in 6 days and 7 by \
                 Alex."
            );
        }
    }
    assert_eq!(
        days.asks("!cw week"),
        "The top coleweight gains of the last 7 days are 14 by Bob and 7 by Alex."
    );
    assert_eq!(
        days.asks("!cw month"),
        "The top coleweight gains of the last 30 days are 16 by Bob in 8 days and 9 by Alex in 9 \
         days."
    );
}

// Each row is the profile and the weight that Alex shows on each day, None while the API is
// hidden, and the gain of the week after the last day.
#[test]
fn a_gain_counts_the_rise_above_the_highest_weight_of_the_same_profile() {
    let apple = |weight| Some(("Apple", weight));
    let banana = |weight| Some(("Banana", weight));
    let cases = [
        // A switch to another profile and back.
        (
            vec![apple(100.0), banana(40.0), banana(45.0), apple(110.0)],
            "15",
        ),
        // Apple is deleted.
        (vec![apple(100.0), banana(3.0), banana(5.0)], "2"),
        // A fall is no gain, and neither is the way back up.
        (
            vec![apple(100.0), apple(90.0), apple(95.0), apple(103.0)],
            "3",
        ),
        (vec![apple(100.0), None, apple(110.0)], "10"),
    ];
    for (reads, gain) in cases {
        let mut days = Days::new();
        for (day, read) in (0..).zip(&reads) {
            days.round(day, |uuid| match read {
                Some((profile, weight)) if uuid == ALEX => weighs(ALEX, *weight, profile),
                _ => fetched(coleweight(uuid), &hidden()),
            });
        }
        let line = days.asks("!cw week");
        let expected = format!("is {gain} by Alex in {} days.", reads.len() - 1);
        assert!(line.ends_with(&expected), "{reads:?}: {line}");
    }
}

#[test]
fn a_deleted_profile_keeps_its_weight_on_the_board() {
    let mut days = Days::new();
    days.round(0, |uuid| weighs(uuid, 100.0, "Apple"));
    days.round(1, |uuid| match uuid {
        ALEX => weighs(ALEX, 3.0, "Banana"),
        uuid => weighs(uuid, 50.0, "Apple"),
    });
    assert!(days.asks("!cw top").contains("Alex at 100"));
}

#[test]
fn before_the_first_round_and_without_a_gain_the_boards_say_so() {
    let mut days = Days::new();
    let none = "There are no coleweights yet. Hybridge reads every member once a day.";
    assert_eq!(days.asks("!cw top"), none);
    assert_eq!(days.asks("!cw month"), NO_GAINS);
    let at = days.at + Duration::from_secs(10);
    assert_eq!(
        on_discord(&mut days.core, "", at),
        format!("**Coleweight top**\n{none}")
    );
    assert_eq!(
        on_discord(&mut days.core, "week", at + Duration::from_secs(10)),
        format!("**Coleweight top**\n{NO_GAINS}")
    );
}

#[test]
fn a_week_without_a_gain_says_so() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0)]));
    days.round(1, weights(&[(ALEX, 100.0)]));
    assert_eq!(
        days.asks("!CW WEEK"),
        "Nobody gained coleweight in the last 7 days."
    );
    assert_eq!(
        days.asks("!cw top Month"),
        "Nobody gained coleweight in the last 30 days."
    );
}

// The recorded table with another cost of the experience.
pub(super) static OTHER_COSTS: LazyLock<String> =
    LazyLock::new(|| COSTS.replacen("2400000", "2500000", 1));

fn failed_costs() -> [Event; 4] {
    let fails = |status, body: &str| super::lookups::answered(Fetch::ColeweightCosts, status, body);
    // The service sends its own errors with status 200.
    [
        fails(502, COSTS),
        fails(200, r#"{"code":102}"#),
        fails(200, "[]"),
        fails(200, r#"[{"cost":"none"}]"#),
    ]
}

#[test]
fn a_cost_table_that_changed_between_two_rounds_sets_new_starting_values() {
    let mut days = Days::new();
    let table = || [costs(&OTHER_COSTS), costs(&OTHER_COSTS)];
    days.round(0, weights(&[(ALEX, 100.0), (BOB, 50.0)]));
    days.round(1, weights(&[(ALEX, 105.0), (BOB, 50.0)]));
    days.round_with(2, table(), weights(&[(ALEX, 80.0)]));
    // The earlier gains stay, and the board shows only weights of the new table.
    assert!(days.asks("!cw week").contains("is 5 by Alex"));
    assert_eq!(
        days.asks("!cw top"),
        "The coleweight leaderboard starts with Alex at 80."
    );
    days.round_with(3, table(), weights(&[(ALEX, 81.0), (BOB, 90.0)]));
    assert!(days.asks("!cw week").contains("is 6 by Alex"));
}

#[test]
fn a_round_whose_cost_table_changed_counts_nothing_and_the_next_one_starts_again() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0)]));
    days.round(1, weights(&[(ALEX, 105.0)]));
    let change = [costs(COSTS), costs(&OTHER_COSTS)];
    days.round_with(2, change, weights(&[(ALEX, 200.0)]));
    assert!(days.asks("!cw week").contains("is 5 by Alex in 1 day."));
    // Even when the table is the one of the first rounds again.
    days.round(3, weights(&[(ALEX, 300.0)]));
    assert!(days.asks("!cw week").contains("is 5 by Alex in 3 days."));
    days.round(4, weights(&[(ALEX, 301.0)]));
    assert!(days.asks("!cw week").contains("is 6 by Alex in 4 days."));
}

#[test]
fn a_round_without_its_second_cost_table_counts_nothing_and_the_next_one_catches_up() {
    for failed in failed_costs() {
        let mut days = Days::new();
        days.round(0, weights(&[(ALEX, 100.0)]));
        days.round_with(1, [costs(COSTS), failed], weights(&[(ALEX, 110.0)]));
        assert_eq!(days.asks("!cw week"), NO_GAINS);
        days.round(2, weights(&[(ALEX, 120.0)]));
        assert!(days.asks("!cw week").contains("is 20 by Alex in 2 days."));
    }
}

#[test]
fn a_round_without_its_first_cost_table_reads_nobody_and_tries_again_in_an_hour() {
    for failed in failed_costs() {
        let mut days = Days::new();
        days.waiting.clear();
        assert_eq!(asked(&days.core.handle(failed, days.at)), []);
        let hour = days.start + Duration::from_secs(3_600);
        let early = days.core.handle(Event::Tick, hour - Duration::from_secs(1));
        assert_eq!(asked(&early), []);
        days.waiting = days.core.handle(Event::Tick, hour);
        days.at = hour;
        days.round(0, weights(&[(ALEX, 100.0)]));
        assert_eq!(
            days.asks("!cw top"),
            "The coleweight leaderboard starts with Alex at 100."
        );
    }
}

#[test]
fn a_member_who_returns_gets_new_starting_values_and_keeps_the_earlier_gains() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0), (BOB, 1.0)]));
    days.round(1, weights(&[(ALEX, 105.0), (BOB, 2.0)]));
    days.core
        .handle(line("[MVP+] Alex left the guild!"), days.at);
    assert!(days.asks("!cw week").contains("is 1 by Bob in 1 day."));
    assert!(!days.asks("!cw top").contains("Alex"));
    // Alex is back before the next round.
    days.core
        .handle(line("[MVP+] Alex joined the guild!"), days.at);
    days.core.handle(mojang("Alex"), days.at);
    let end = days.round(2, weights(&[(ALEX, 200.0), (BOB, 2.0)]));
    assert!(end.read.contains(&ALEX));
    assert!(
        days.asks("!cw week")
            .contains("are 5 by Alex in 2 days and 1 by Bob in 2 days.")
    );
    days.round(3, weights(&[(ALEX, 201.5), (BOB, 2.0)]));
    assert!(days.asks("!cw week").contains("are 6.5 by Alex in 3 days"));
}

// The saves of these actions reach the database, and the bridge starts again with it.
fn after_a_restart(days: Days, folder: &Folder, actions: Vec<Action>) -> Days {
    let database = folder.0.join("hybridge.db");
    let store = Store::open(&database).unwrap();
    let time = wall(0) + (days.at - days.start);
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, time).unwrap();
        }
    }
    drop(store);
    let kept = Kept {
        coleweight: Store::open(&database)
            .unwrap()
            .kept(time)
            .unwrap()
            .coleweight,
        ..members(vec![])
    };
    Days::with((leaderboards_on().with_wall_start(time), kept))
}

#[test]
fn a_restart_keeps_the_history_and_reads_nobody_again_that_day() {
    let folder = Folder::new("coleweight");
    let mut days = Days::new();
    let mut actions = days
        .round(0, weights(&[(ALEX, 100.0), (BOB, 50.0)]))
        .actions;
    actions.extend(days.round(1, weights(&[(ALEX, 105.0)])).actions);
    let mut days = after_a_restart(days, &folder, actions);
    assert_eq!(asked(&days.waiting), []);
    assert!(days.asks("!cw week").contains("is 5 by Alex in 1 day."));
    assert!(days.asks("!cw top").contains("Alex at 105 and Bob at 50."));
    // The second round started a day after the start of the first bridge, 2 seconds after its
    // clock, and this one started some seconds later.
    let due = days.core.handle(Event::Tick, days.start + DAY);
    days.waiting = due;
    days.at = days.start + DAY;
    let end = days.round(0, weights(&[(ALEX, 107.0), (BOB, 53.0)]));
    let line = days.asks("!cw week");
    assert!(
        line.contains("are 7 by Alex in 2 days and 3 by Bob in 2 days."),
        "{line}"
    );
    let days = after_a_restart(days, &folder, end.actions);
    assert_eq!(asked(&days.waiting), []);
}

#[test]
fn the_history_of_a_member_goes_30_days_after_the_leave() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0), (BOB, 1.0)]));
    let left = days.at;
    days.core.handle(line("[MVP+] Alex left the guild!"), left);
    let without_alex = || {
        members_page::list_of(vec![
            line("                             -- Guild Master --"),
            members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
            line("                             -- Member --"),
            members_page::listed("Bob ●  ", &[false]),
        ])
    };
    // The players whom the member list forgets, which the bridge reads every 6 hours.
    let forgotten = |core: &mut Core, at| {
        let ticked = core.handle(Event::Tick, at);
        let sent = sends_over_time(core, ticked, at);
        assert!(sent.contains(&Action::SendInGame("g members".into())));
        let at = at + Duration::from_secs(6);
        let mut actions = members_page::feed(core, without_alex(), at);
        // The names are old by then, so the list waits for Mojang.
        for player in ["Bob", "TIDEWATERRRRRRRR"] {
            actions.extend(core.handle(mojang(player), at));
        }
        let rows = actions.into_iter().filter_map(|action| match action {
            Action::Save(Part::Coleweight(ColeweightChange::Forgotten(players))) => Some(players),
            _ => None,
        });
        rows.flatten().collect::<Vec<_>>()
    };
    let last = left + DAY * 30;
    let hours = |count: u64| Duration::from_secs(3_600 * count);
    assert_eq!(forgotten(&mut days.core, last - hours(7)), []);
    // Carl and Steve, whom the bridge did not see leaving, had no good read.
    assert_eq!(forgotten(&mut days.core, last), [ALEX]);
    assert_eq!(forgotten(&mut days.core, last + hours(7)), []);
}

fn gained(rows: &[(PlayerUuid, u64, f64)]) -> ColeweightHistory {
    ColeweightHistory {
        // No round comes during the test.
        last_round: Some(wall(0)),
        gains: (rows.iter())
            .map(|(uuid, days, gain)| ColeweightGain {
                uuid: *uuid,
                at: wall(0) - Duration::from_secs(86_400 * days),
                since: None,
                gain: *gain,
            })
            .collect(),
        ..ColeweightHistory::default()
    }
}

// The line and the last fact of the card that Steve gets for !cw and /coleweight.
fn own_coleweight(settings: Settings, history: ColeweightHistory) -> (String, (String, String)) {
    let kept = Kept {
        coleweight: history,
        ..members(vec![])
    };
    let (mut core, now, _) = logged_in((settings, kept));
    core.handle(steve_types("!cw"), now);
    let answered = core.handle(fetched(coleweight(STEVE), GOOD), now);
    let sent = sends_over_time(&mut core, answered, now);
    let [.., Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    // The answer still counts, so it comes at once.
    let event = super::interaction_answers::slash_with(OTHER_CHANNEL, "coleweight", &["Steve"]);
    let shown = core.handle(event, now + Duration::from_secs(10));
    let card = shown.iter().find_map(|action| match action {
        Action::EditResponse { card, .. } => facts_of(card).pop(),
        _ => None,
    });
    (line.clone(), card.unwrap())
}

#[test]
fn cw_shows_what_a_guild_member_gained_in_the_last_7_days() {
    let base = "gc Steve has 727.59 coleweight, at global place 17,745, in the top 13.33% of the leaderboard";
    let plain = || ("Profile".to_string(), "Banana".to_string());
    let fact = |name: &str, value: &str| (name.to_string(), value.to_string());
    let week = [
        (STEVE, 9, 0.0),
        (STEVE, 8, 50.0),
        (STEVE, 3, 10.0),
        (STEVE, 0, 2.5),
    ];
    let cases = [
        (
            gained(&week),
            ", and gained 12.5 in the last 7 days.",
            fact("Gain in 7 days", "12.5"),
        ),
        (
            gained(&[(STEVE, 3, 0.0), (STEVE, 0, 2.5)]),
            ", and gained 2.5 in the last 3 days.",
            fact("Gain in 3 days", "2.5"),
        ),
        (
            gained(&[(STEVE, 1, 0.0), (STEVE, 0, 0.0)]),
            ", and gained nothing in the last day.",
            fact("Gain in 1 day", "0"),
        ),
        // Too little history, and none at all.
        (gained(&[(STEVE, 0, 0.0)]), ".", plain()),
        (gained(&[(ALEX, 9, 0.0), (ALEX, 0, 1.0)]), ".", plain()),
    ];
    for (history, end, fact) in cases {
        let (line, card) = own_coleweight(leaderboards_on(), history);
        assert_eq!(line, format!("{base}{end}"));
        assert_eq!(card, fact);
    }
    let off = own_coleweight(super::coleweight::coleweight_on(), gained(&week));
    assert_eq!(off, (format!("{base}."), plain()));
}

#[test]
fn the_purge_list_shows_the_gain_of_30_days() {
    let history = || {
        gained(&[
            (ALEX, 40, 0.0),
            (ALEX, 35, 7.0),
            (ALEX, 20, 1_000.0),
            (ALEX, 0, 0.5),
            (BOB, 12, 0.0),
            (BOB, 0, 0.0),
        ])
    };
    let listed = |settings: Settings| {
        let settings = settings
            .with_last_seen_days(Some(30))
            .with_protected_ranks(vec!["Officer".into(), "Elite".into()]);
        let kept = Kept {
            coleweight: history(),
            ..members(vec![])
        };
        let (mut core, now) =
            super::purge::listed_without_key((settings, kept), members_page::four_members());
        super::purge::review(&mut core, now)
    };
    let text = listed(leaderboards_on());
    assert!(
        text.contains("Alex · Member · seen <t:1690000000:R> · 1,000.5 coleweight in 30 days"),
        "{text}"
    );
    assert!(
        text.contains("Bob · Member · seen <t:1690000000:R> · 0 coleweight in 12 days"),
        "{text}"
    );
    let off = listed(super::coleweight::coleweight_on());
    assert!(!off.contains("coleweight in"), "{off}");
}

#[test]
fn a_leave_during_a_round_keeps_the_gain_up_to_the_read() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0)]));
    let mut at = days.start + DAY;
    let mut actions = days.core.handle(Event::Tick, at);
    let answer = weights(&[(ALEX, 104.0)]);
    let mut tables = 0;
    while tables < 2 {
        match asked(&actions)[..] {
            [Fetch::ColeweightCosts] => {
                tables += 1;
                if tables == 2 {
                    at += Duration::from_secs(1);
                    days.core.handle(line("[MVP+] Alex left the guild!"), at);
                }
                actions = days.core.handle(costs(COSTS), at);
            }
            [Fetch::Coleweight(uuid)] => actions = days.core.handle(answer(uuid), at),
            _ => {
                at += Duration::from_secs(1);
                actions = days.core.handle(Event::Tick, at);
            }
        }
    }
    days.core.handle(line("[MVP+] Alex joined the guild!"), at);
    days.core.handle(mojang("Alex"), at);
    assert!(on_discord(&mut days.core, "week", at).contains("#1 **Alex** · 4 in 1 day"));
}
