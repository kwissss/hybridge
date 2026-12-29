use super::database_tests::backups;
use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::JoinLink;
use crate::bridge::tests::{ALEX, STEVE};

fn stored(uuid: PlayerUuid, username: &str, until: u64) -> JoinLink {
    JoinLink {
        uuid,
        username: username.into(),
        until: UNIX_EPOCH + Duration::from_secs(until),
    }
}

#[test]
fn a_database_of_version_18_keeps_its_token_and_has_no_stored_names() {
    let folder = Folder::new("migrate-join-links");
    let connection = database_at(&folder, 18);
    connection
        .execute_batch(&format!(
            "{TOKEN}; INSERT INTO settings (key, value) VALUES ('commands.prefix', '?');"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    assert_eq!(
        store.settings().unwrap(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    assert_eq!(kept(&store).join_links, []);
    save(&store, Part::JoinLinks(vec![stored(STEVE, "steve", 600)]));
    assert_eq!(kept(&store).join_links, [stored(STEVE, "steve", 600)]);
    assert_eq!(backups(&folder), ["hybridge.db.v18.bak"]);
}

#[test]
fn the_stored_names_survive_a_restart_and_a_save_replaces_them() {
    let folder = Folder::new("join-links");
    let rows = [stored(STEVE, "steve", 600), stored(ALEX, "steve", 300)];
    let store = Store::open(&folder.database()).unwrap();
    save(&store, Part::JoinLinks(rows.to_vec()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    // The name that goes first comes first.
    assert_eq!(kept(&store).join_links, [rows[1].clone(), rows[0].clone()]);
    save(&store, Part::JoinLinks(vec![rows[0].clone()]));
    assert_eq!(kept(&store).join_links, [rows[0].clone()]);
    save(&store, Part::JoinLinks(Vec::new()));
    assert_eq!(kept(&store).join_links, []);
}
