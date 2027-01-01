use super::migration_tests::database_at;
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::{ALEX, POLARBLUNK, STEVE};
use crate::bridge::{FirstListed, Seen};

fn first_listed(uuid: PlayerUuid, at: u64) -> FirstListed {
    FirstListed {
        uuid,
        at: UNIX_EPOCH + Duration::from_secs(at),
    }
}

fn changes(written: Vec<FirstListed>, removed: Vec<PlayerUuid>) -> Part {
    Part::FirstListed(RowChanges { written, removed })
}

#[test]
fn first_listed_times_survive_a_restart_and_a_save_changes_only_its_rows() {
    let folder = Folder::new("first-listed");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).first_listed, []);
    let rows = vec![
        first_listed(STEVE, 1_700_000_000),
        first_listed(POLARBLUNK, 1_700_000_100),
        first_listed(ALEX, 1_700_000_050),
    ];
    save(&store, changes(rows, vec![]));
    let newer = first_listed(STEVE, 1_700_000_200);
    save(&store, changes(vec![newer.clone()], vec![ALEX]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).first_listed,
        [first_listed(POLARBLUNK, 1_700_000_100), newer]
    );
}

#[test]
fn a_database_of_version_24_keeps_its_last_seen_times_and_has_no_first_listed_times() {
    let folder = Folder::new("migrate-first-listed");
    let connection = database_at(&folder, 24);
    connection
        .execute(
            "INSERT INTO last_seen (uuid, at) VALUES (?1, 1700000000)",
            [STEVE],
        )
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    let seen = Seen {
        uuid: STEVE,
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    };
    assert_eq!(kept(&store).last_seen, [seen]);
    assert_eq!(kept(&store).first_listed, []);
    let alex = first_listed(ALEX, 1_700_000_050);
    save(&store, changes(vec![alex.clone()], vec![]));
    assert_eq!(kept(&store).first_listed, [alex]);
}
