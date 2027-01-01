use super::migration_tests::database_at;
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::STEVE;

#[test]
fn the_release_that_an_alert_told_about_survives_a_restart() {
    let folder = Folder::new("told-release");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).told_release, None);
    save(&store, Part::ToldRelease(Some("0.4.0".into())));
    save(&store, Part::ToldRelease(Some("0.5.0".into())));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).told_release.as_deref(), Some("0.5.0"));
}

#[test]
fn a_database_of_version_25_keeps_its_values_and_has_no_told_release() {
    let folder = Folder::new("migrate-told-release");
    let connection = database_at(&folder, 25);
    connection
        .execute_batch("INSERT INTO announced_version (id, version) VALUES (1, '0.4.0');")
        .unwrap();
    connection
        .execute("INSERT INTO rank_holds (uuid) VALUES (?1)", [STEVE])
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).announced_version.as_deref(), Some("0.4.0"));
    assert_eq!(kept(&store).rank_holds, [STEVE]);
    assert_eq!(kept(&store).told_release, None);
    save(&store, Part::ToldRelease(Some("0.5.0".into())));
    assert_eq!(kept(&store).told_release.as_deref(), Some("0.5.0"));
}
