use super::migration_tests::database_at;
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::STEVE;

#[test]
fn the_time_of_the_last_patch_notes_survives_a_restart() {
    let folder = Folder::new("last-patch-notes");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).last_patch_notes, None);
    let at = |seconds| Some(UNIX_EPOCH + Duration::from_secs(seconds));
    save(&store, Part::LastPatchNotes(at(1_700_000_000)));
    save(&store, Part::LastPatchNotes(at(1_700_000_001)));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).last_patch_notes, at(1_700_000_001));
}

#[test]
fn a_database_of_version_26_keeps_its_values_and_has_no_patch_notes() {
    let folder = Folder::new("migrate-last-patch-notes");
    let connection = database_at(&folder, 26);
    connection
        .execute_batch("INSERT INTO told_release (id, version) VALUES (1, '0.4.0');")
        .unwrap();
    connection
        .execute("INSERT INTO rank_holds (uuid) VALUES (?1)", [STEVE])
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).told_release.as_deref(), Some("0.4.0"));
    assert_eq!(kept(&store).rank_holds, [STEVE]);
    assert_eq!(kept(&store).last_patch_notes, None);
    let at = Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    save(&store, Part::LastPatchNotes(at));
    assert_eq!(kept(&store).last_patch_notes, at);
}
