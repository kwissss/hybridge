use super::migration_tests::database_at;
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::ChipAccount;
use crate::bridge::tests::{ALEX, POLARBLUNK, STEVE};

fn account(uuid: PlayerUuid, balance: u64, last_daily: Option<u32>) -> ChipAccount {
    ChipAccount {
        uuid,
        balance,
        online_parts: 3_599_999,
        last_daily,
        streak: 4,
    }
}

fn written(accounts: Vec<ChipAccount>) -> Part {
    Part::Chips(RowChanges {
        written: accounts,
        removed: vec![],
    })
}

#[test]
fn chips_survive_a_restart_and_a_save_changes_only_its_rows() {
    let folder = Folder::new("chips");
    let store = Store::open(&folder.database()).unwrap();
    let first = vec![
        account(STEVE, 500, None),
        account(POLARBLUNK, 0, Some(19_675)),
        account(ALEX, 9_000_000_000_000, Some(19_674)),
    ];
    save(&store, written(first));
    save(&store, written(vec![account(STEVE, 750, Some(19_675))]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).chips,
        [
            account(POLARBLUNK, 0, Some(19_675)),
            account(STEVE, 750, Some(19_675)),
            account(ALEX, 9_000_000_000_000, Some(19_674)),
        ]
    );
}

#[test]
fn a_database_of_version_23_keeps_its_values_and_has_no_chips() {
    let folder = Folder::new("migrate-chips");
    let connection = database_at(&folder, 23);
    connection
        .execute("INSERT INTO rank_holds (uuid) VALUES (?1)", [STEVE])
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).rank_holds, [STEVE]);
    assert_eq!(kept(&store).chips, []);
    let steve = account(STEVE, 600, None);
    save(&store, written(vec![steve.clone()]));
    assert_eq!(kept(&store).chips, [steve]);
}
