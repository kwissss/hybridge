// How long the player history keeps its rows.
use super::tests::{answer, at, commissions, file, networths, open, rows, total, write};
use super::*;
use crate::bridge::Fetch;
use crate::bridge::tests::{ALEX, STEVE};
use crate::store::tests::Folder;

const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;

fn set(value: HistoryKeep) -> Setting<HistoryKeep> {
    let var = "HYBRIDGE__PLAYER_HISTORY__KEEP".into();
    Setting {
        value,
        source: Source::Env { var },
    }
}

const NOT_SET: Setting<HistoryKeep> = Setting {
    value: HistoryKeep::Days(7),
    source: Source::Default,
};

// A file with a record and a total of each time, which no start and no write has shortened.
fn history_of(folder: &Folder, times: &[u64]) {
    let mut history = open(folder);
    for (count, &seconds) in times.iter().enumerate() {
        let read = commissions(STEVE, count as u64, at(seconds));
        write(&mut history, read, at(seconds));
        let total = PlayerHistoryEntry::Networth(total(1.0, at(seconds)));
        write(&mut history, total, at(seconds));
    }
}

fn restarts(folder: &Folder, keep: &Setting<HistoryKeep>, now: u64) -> PlayerHistory {
    PlayerHistory::open(&file(folder), keep, at(now), drop).unwrap()
}

// The times of the records, which the totals have too.
fn kept(folder: &Folder) -> Vec<u64> {
    let records: Vec<i64> = rows(folder).iter().map(|row| row.4).collect();
    let totals: Vec<i64> = networths(folder).iter().map(|row| row.0).collect();
    assert_eq!(records, totals);
    records.iter().map(|&seconds| seconds as u64).collect()
}

#[test]
fn a_start_deletes_what_is_older_than_the_days_and_an_hour() {
    let now = 400 * DAY;
    let year = now - 365 * DAY - HOUR;
    let week = now - 7 * DAY - HOUR;
    let times = [year - 1, year, week - 1, week, now];
    for (keep, stays) in [
        (HistoryKeep::Days(7), &times[3..]),
        (HistoryKeep::Days(365), &times[1..]),
        (HistoryKeep::Forever, &times[..]),
    ] {
        let folder = Folder::new("history-keep");
        history_of(&folder, &times);
        // A variable that is set counts also on a long history.
        let history = restarts(&folder, &set(keep), now);
        assert!(!history.variable_missing, "{keep:?}");
        assert_eq!(kept(&folder), stays, "{keep:?}");
    }
}

#[test]
fn a_write_deletes_the_old_rows_too() {
    let folder = Folder::new("history-write-deletes");
    history_of(&folder, &[0, DAY]);
    let mut history = restarts(&folder, &set(HistoryKeep::Days(7)), DAY);
    let now = 7 * DAY + HOUR + 1;
    write(&mut history, commissions(ALEX, 1, at(now)), at(now));
    write(
        &mut history,
        PlayerHistoryEntry::Networth(total(1.0, at(now))),
        at(now),
    );
    assert_eq!(kept(&folder), [DAY, now]);
}

#[test]
fn a_start_gives_the_space_of_the_deleted_rows_back() {
    let folder = Folder::new("history-space");
    let mut history = open(&folder);
    // Numbers that do not compress well, of 200 pages in all.
    for read in 0..20_u64 {
        let mut number = read + 1;
        let numbers: Vec<u64> = std::iter::repeat_with(|| {
            number = number
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            number
        })
        .take(4_000)
        .collect();
        let body = format!(r#"{{"success":true,"player":{{"numbers":{numbers:?}}}}}"#);
        write(
            &mut history,
            answer(Fetch::Player(STEVE), &body, at(read)),
            at(read),
        );
    }
    drop(history);
    let size = || std::fs::metadata(file(&folder)).unwrap().len();
    let before = size();
    assert!(before > 500_000, "{before}");
    drop(restarts(&folder, &set(HistoryKeep::Days(7)), 30 * DAY));
    let after = size();
    assert!(after < 50_000, "{after}");
}

#[test]
fn a_lost_variable_deletes_nothing_of_a_history_of_more_than_30_days() {
    for (label, last, deletes) in [
        ("30 days", 30 * DAY, true),
        ("a second more", 30 * DAY + 1, false),
    ] {
        let folder = Folder::new("history-lost-variable");
        history_of(&folder, &[0, last]);
        let mut history = restarts(&folder, &NOT_SET, last);
        assert_eq!(history.variable_missing, !deletes, "{label}");
        let expected = if deletes { vec![last] } else { vec![0, last] };
        assert_eq!(kept(&folder), expected, "{label}");
        // The decision holds for the writes of this run too.
        let later = last + DAY;
        write(&mut history, commissions(ALEX, 1, at(later)), at(later));
        write(
            &mut history,
            PlayerHistoryEntry::Networth(total(1.0, at(later))),
            at(later),
        );
        assert_eq!(kept(&folder), [expected, vec![later]].concat(), "{label}");
    }
}

// The oldest time is in one table, and the newest in the other.
#[test]
fn the_records_and_the_totals_count_together_for_the_30_days() {
    let folder = Folder::new("history-both-tables");
    let mut history = open(&folder);
    let now = 31 * DAY;
    write(
        &mut history,
        PlayerHistoryEntry::Networth(total(1.0, at(0))),
        at(0),
    );
    write(&mut history, commissions(STEVE, 1, at(now)), at(now));
    assert!(restarts(&folder, &NOT_SET, now).variable_missing);
}

#[test]
fn a_bridge_with_the_default_that_was_off_for_5_weeks_deletes_its_old_rows() {
    let folder = Folder::new("history-off-for-weeks");
    history_of(&folder, &[0, 6 * DAY]);
    let history = restarts(&folder, &NOT_SET, 41 * DAY);
    assert!(!history.variable_missing);
    assert_eq!(kept(&folder), [] as [u64; 0]);
}

#[test]
fn a_record_that_did_not_change_for_40_days_does_not_make_the_history_long() {
    let folder = Folder::new("history-unchanged-for-weeks");
    let mut history = open(&folder);
    let now = 40 * DAY;
    for seconds in [0, now] {
        write(
            &mut history,
            commissions(STEVE, 1, at(seconds)),
            at(seconds),
        );
    }
    write(
        &mut history,
        commissions(ALEX, 1, at(now - 8 * DAY)),
        at(now),
    );
    let times = || -> Vec<(i64, i64)> { rows(&folder).iter().map(|row| (row.3, row.4)).collect() };
    let (steve, alex) = ((0, now as i64), (now - 8 * DAY) as i64);
    assert_eq!(times(), [steve, (alex, alex)]);
    assert!(!restarts(&folder, &NOT_SET, now).variable_missing);
    assert_eq!(times(), [steve]);
}

#[test]
fn a_running_bridge_that_got_no_question_for_31_days_deletes_at_the_next_one() {
    let folder = Folder::new("history-quiet-month");
    let mut history = restarts(&folder, &NOT_SET, 0);
    write(&mut history, commissions(STEVE, 1, at(0)), at(0));
    let now = 31 * DAY;
    write(&mut history, commissions(ALEX, 1, at(now)), at(now));
    let times: Vec<i64> = rows(&folder).iter().map(|row| row.4).collect();
    assert_eq!(times, [now as i64]);
}
