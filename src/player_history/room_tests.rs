// What the player history does while its volume is nearly full.
use serde_json::json;

use super::keep_tests::{restarts, set};
use super::tests::{
    APPLE, PEAR, answer, at, commissions, file, large, networths, noise, rows, total, write,
};
use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{Fetch, PlayerUuid};
use crate::store::tests::Folder;

const LEAST: u64 = 64 << 20;
const WEEK: PlayerHistoryKeep = PlayerHistoryKeep::Days(7);

// Five large records of Steve, a second apart.
fn five(folder: &Folder, keep: PlayerHistoryKeep) -> PlayerHistory {
    let mut history = restarts(folder, &set(keep), 0);
    for read in 0..5 {
        write(&mut history, large(STEVE, read, at(read)), at(read));
    }
    history
}

fn write_with(
    history: &mut PlayerHistory,
    entry: PlayerHistoryEntry,
    now: u64,
    free: u64,
) -> Option<PlayerHistoryNews> {
    history.write(&entry, at(now), free).unwrap().unwrap();
    history.short_of_room.take()
}

fn kept(folder: &Folder) -> Vec<(PlayerUuid, i64)> {
    (rows(folder).into_iter())
        .map(|row| (PlayerUuid::parse(&row.1.unwrap()).unwrap(), row.4))
        .collect()
}

fn size(folder: &Folder) -> u64 {
    std::fs::metadata(file(folder)).unwrap().len()
}

// An answer about Steve with these numbers in Apple and in Pear, in this order.
fn two_profiles([apple, pear]: [Vec<u64>; 2], read_at: SystemTime) -> PlayerHistoryEntry {
    let profiles = [(APPLE, apple), (PEAR, pear)].map(|(id, numbers)| {
        let member = json!({"leveling": {"experience": 1}, "numbers": numbers});
        json!({"profile_id": id, "members": {STEVE.as_str(): member}})
    });
    let body = json!({"success": true, "profiles": profiles}).to_string();
    answer(Fetch::Profiles(STEVE), &body, read_at)
}

#[test]
fn on_a_nearly_full_volume_a_new_record_takes_the_place_of_the_oldest() {
    let folder = Folder::new("history-room-days");
    let mut history = five(&folder, WEEK);
    let before = size(&folder);

    let news = write_with(&mut history, large(ALEX, 9, at(9)), 9, LEAST);
    assert_eq!(news, None);
    let steve: Vec<_> = (0..5).map(|read| (STEVE, read)).collect();
    assert_eq!(kept(&folder), [&steve[..], &[(ALEX, 9)]].concat());
    let grown = size(&folder);
    assert!(grown > before + 30_000, "{grown}");

    let news = write_with(&mut history, large(ALEX, 10, at(10)), 10, LEAST - 1);
    assert_eq!(news, Some(PlayerHistoryNews::OldestDeleted));
    let after = kept(&folder);
    assert_eq!(after.last(), Some(&(ALEX, 10)));
    // No more of the oldest than the record needs.
    let left = after.len();
    assert!((5..=6).contains(&left), "{after:?}");
    assert_eq!(after[..left - 2], steve[steve.len() - (left - 2)..]);
    assert!(size(&folder) <= grown + 4 * 4_096, "{}", size(&folder));

    let news = write_with(&mut history, large(ALEX, 11, at(11)), 11, LEAST);
    assert_eq!(news, None);
    assert_eq!(kept(&folder).len(), left + 1);
}

#[test]
fn on_a_nearly_full_volume_a_history_without_an_end_deletes_and_stores_nothing() {
    let folder = Folder::new("history-room-forever");
    let mut history = five(&folder, PlayerHistoryKeep::Forever);
    write(&mut history, commissions(ALEX, 1, at(5)), at(5));
    let mut expected = kept(&folder);
    let news = write_with(&mut history, large(ALEX, 9, at(9)), 9, 0);
    assert_eq!(news, Some(PlayerHistoryNews::NothingStored));
    assert_eq!(kept(&folder), expected);
    // A networth is too small to matter.
    let networth = PlayerHistoryEntry::Networth(total(1.0, at(9)));
    assert_eq!(write_with(&mut history, networth, 9, 0), None);
    assert_eq!(networths(&folder).len(), 1);

    // An unchanged answer takes no space.
    let news = write_with(&mut history, commissions(ALEX, 1, at(10)), 10, 0);
    assert_eq!(news, None);
    expected[5].1 = 10;
    assert_eq!(kept(&folder), expected);
}

#[test]
fn on_a_nearly_full_volume_the_space_of_the_old_records_counts_first() {
    let folder = Folder::new("history-room-old");
    let mut history = five(&folder, WEEK);
    let now = 8 * 86_400;
    let news = write_with(&mut history, large(ALEX, 9, at(now)), now, 0);
    assert_eq!(news, None);
    assert_eq!(kept(&folder), [(ALEX, now as i64)]);
}

// Another program has filled the disk.
#[test]
fn a_record_that_is_larger_than_the_whole_history_is_stored_beside_it() {
    let folder = Folder::new("history-room-small");
    let mut history = restarts(&folder, &set(WEEK), 0);
    write(&mut history, commissions(STEVE, 1, at(0)), at(0));
    let news = write_with(&mut history, large(ALEX, 9, at(9)), 9, 0);
    assert_eq!(news, None);
    assert_eq!(kept(&folder), [(STEVE, 0), (ALEX, 9)]);
}

#[test]
fn an_answer_with_two_profiles_does_not_replace_its_own_first_record() {
    let folder = Folder::new("history-room-profiles");
    let mut history = restarts(&folder, &set(WEEK), 0);
    write(&mut history, commissions(ALEX, 1, at(0)), at(0));
    let read = two_profiles([noise(1), noise(2)], at(9));
    assert_eq!(write_with(&mut history, read, 9, 0), None);
    assert_eq!(kept(&folder), [(ALEX, 0), (STEVE, 9), (STEVE, 9)]);
}

#[test]
fn a_changed_profile_does_not_replace_the_unchanged_one_of_the_same_answer() {
    let folder = Folder::new("history-room-unchanged");
    let mut history = restarts(&folder, &set(WEEK), 0);
    let read = two_profiles([vec![], noise(2)], at(0));
    write(&mut history, read, at(0));
    write(&mut history, large(ALEX, 5, at(1)), at(1));
    // Apple grew, and its old record is too small to make the room.
    let read = two_profiles([noise(1), noise(2)], at(9));
    let news = write_with(&mut history, read, 9, 0);
    assert_eq!(news, Some(PlayerHistoryNews::OldestDeleted));
    let pear: Vec<_> = (rows(&folder).into_iter())
        .filter(|row| row.2.as_deref() == Some(PEAR))
        .map(|row| (row.3, row.4))
        .collect();
    assert_eq!(pear, [(0, 9)]);
}

// Records that share a page.
#[test]
fn a_small_record_takes_the_place_of_as_few_small_ones() {
    let folder = Folder::new("history-room-shared-page");
    let mut history = restarts(&folder, &set(WEEK), 0);
    for read in 0..10 {
        write(&mut history, commissions(STEVE, read, at(read)), at(read));
    }
    let news = write_with(&mut history, commissions(ALEX, 1, at(10)), 10, 0);
    assert_eq!(news, Some(PlayerHistoryNews::OldestDeleted));
    let left = kept(&folder).len();
    assert!((9..=10).contains(&left), "{left}");
}
