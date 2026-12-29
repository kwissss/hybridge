use super::database_tests::backups;
use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::MessageRef;

fn posted(message: u64) -> MessageRef {
    MessageRef {
        channel: member(47),
        message: member(message),
    }
}

#[test]
fn a_database_of_version_19_keeps_its_values_and_has_no_link_message() {
    let folder = Folder::new("migrate-link-message");
    let connection = database_at(&folder, 19);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO settings (key, value) VALUES ('joining.waitlist_channel', '50');
             INSERT INTO sign_up (id, channel, message) VALUES (1, 50, 60);"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    assert_eq!(
        store.settings().unwrap(),
        [("joining.waitlist_channel".to_string(), "50".to_string())]
    );
    let state = kept(&store);
    let sign_up = MessageRef {
        channel: member(50),
        message: member(60),
    };
    assert_eq!(state.waitlist.sign_up, Some(sign_up));
    assert_eq!(state.link_message, None);
    save(&store, Part::LinkMessage(Some(posted(70))));
    assert_eq!(kept(&store).link_message, Some(posted(70)));
    assert_eq!(backups(&folder), ["hybridge.db.v19.bak"]);
}

#[test]
fn the_link_message_survives_a_restart_and_a_save_replaces_it() {
    let folder = Folder::new("link-message");
    let store = Store::open(&folder.database()).unwrap();
    save(&store, Part::LinkMessage(Some(posted(70))));
    save(&store, Part::LinkMessage(Some(posted(71))));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_message, Some(posted(71)));
    save(&store, Part::LinkMessage(None));
    assert_eq!(kept(&store).link_message, None);
}
