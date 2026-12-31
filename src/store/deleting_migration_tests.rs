// The migrations that delete stored data for good, so that the file does not hold it anymore.
use super::database_tests::backups;
use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, member};
use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{Change, JoinDate, Link};

// SQLite writes a number of this size as 4 bytes, the highest first.
fn file_holds(folder: &Folder, bytes: &[u8]) -> bool {
    let file = std::fs::read(folder.database()).unwrap();
    file.windows(bytes.len()).any(|window| window == bytes)
}

#[test]
fn a_database_of_version_14_loses_its_guild_experience_and_keeps_join_dates_and_links() {
    let folder = Folder::new("migrate-guild-experience");
    let connection = database_at(&folder, 14);
    // 100 members with 31 days each fill more than one page.
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO join_dates (uuid, joined) VALUES ('{0}', 1700000000);
             INSERT INTO links (discord, uuid) VALUES (7, '{0}');
             WITH RECURSIVE n (i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 3099)
             INSERT INTO guild_experience (uuid, day, experience)
             SELECT printf('%032x', i / 31), printf('2026-12-%02d', i % 31 + 1), i FROM n;
             INSERT INTO guild_data_read (id, at) VALUES (1, 1797854401);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let read_at = 1_797_854_401_u32.to_be_bytes();
    assert!(file_holds(&folder, b"2026-12-"));
    assert!(file_holds(&folder, &read_at));
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    let joined = JoinDate {
        uuid: STEVE,
        joined: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        celebrated: None,
    };
    assert_eq!(state.join_dates, [joined]);
    let link = Link {
        discord: member(7),
        uuid: STEVE,
    };
    assert_eq!(state.links, [link]);
    drop(store);
    let connection = Connection::open(folder.database()).unwrap();
    let tables: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema
             WHERE tbl_name IN ('guild_experience', 'guild_data_read')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    assert!(!file_holds(&folder, b"2026-12-"));
    assert!(!file_holds(&folder, &read_at));
    assert_eq!(backups(&folder), ["hybridge.db.v14.bak"]);
}

#[test]
fn a_database_of_version_15_loses_the_refused_links_and_the_setting_also_from_the_file() {
    let folder = Folder::new("migrate-link-refusals");
    let connection = database_at(&folder, 15);
    connection
        .execute_batch(&format!(
            "INSERT INTO settings (key, value) VALUES
             ('commands.prefix', '?'), ('discord.auto_link', 'false'), ('commands.fun', 'false');
             INSERT INTO links (discord, uuid) VALUES (7, '{STEVE}');
             INSERT INTO link_notices (discord, uuid) VALUES (7, '{STEVE}');
             INSERT INTO link_refusals (uuid, discord, named, place)
             VALUES ('{ALEX}', 8, 'harbor.moth', 0), ('{STEVE}', 9, 'quill.moth', 1);"
        ))
        .unwrap();
    drop(connection);
    let deleted = [
        "discord.auto_link",
        ALEX.as_str(),
        "harbor.moth",
        "quill.moth",
    ];
    let in_file = || deleted.map(|text| file_holds(&folder, text.as_bytes()));
    assert_eq!(in_file(), [true; 4]);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(in_file(), [false; 4]);
    let mut settings = store.settings().unwrap();
    settings.sort();
    assert_eq!(
        settings,
        [("commands.fun", "false"), ("commands.prefix", "?")]
            .map(|(key, value)| (key.to_string(), value.to_string()))
    );
    let steve = Link {
        discord: member(7),
        uuid: STEVE,
    };
    assert_eq!(kept(&store).links, std::slice::from_ref(&steve));
    assert_eq!(kept(&store).link_notices, [steve]);
    assert_eq!(backups(&folder), ["hybridge.db.v15.bak"]);
}

// Each unlink of an auto-link added a refusal, and a new link took the refusal of its member away,
// as release 0.1.10 saved them. It replaced all rows each time, so SQLite moved them between pages
// and left copies in the pages that it freed.
fn refusals_saved_often(connection: &Connection) {
    let refusal = |i: u64| {
        let scattered = u128::from(i + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835);
        (format!("{scattered:032x}"), format!("harbor.moth.{i:04}"))
    };
    let grown = (1..=100).map(|count| 0..count);
    let shrunk = (1..=50).map(|gone| gone..100);
    for rows in grown.chain(shrunk) {
        connection
            .execute_batch("BEGIN; DELETE FROM link_refusals")
            .unwrap();
        for (place, i) in (0_i64..).zip(rows) {
            let (uuid, named) = refusal(i);
            connection
                .execute(
                    "INSERT INTO link_refusals (uuid, discord, named, place)
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![uuid, 100_000 + place, named, place],
                )
                .unwrap();
        }
        connection.execute_batch("COMMIT").unwrap();
    }
}

fn names_left(folder: &Folder) -> usize {
    let files = [folder.database(), folder.0.join("hybridge.db-wal")];
    let count = |bytes: Vec<u8>| {
        (bytes.windows(12))
            .filter(|window| *window == b"harbor.moth.")
            .count()
    };
    (files.iter().flat_map(std::fs::read)).map(count).sum()
}

#[test]
fn no_copy_of_a_deleted_row_stays_in_the_files_of_a_database_with_many_saves() {
    for journal in ["delete", "wal"] {
        let folder = Folder::new(&format!("migrate-many-saves-{journal}"));
        let connection = database_at(&folder, 13);
        connection
            .execute_batch(&format!("{TOKEN}; PRAGMA journal_mode = {journal};"))
            .unwrap();
        refusals_saved_often(&connection);
        drop(connection);
        assert_ne!(names_left(&folder), 0, "{journal}");
        // The store is still open, so SQLite has not cleaned up a WAL file by itself.
        let store = Store::open(&folder.database()).unwrap();
        assert_eq!(names_left(&folder), 0, "{journal}");
        assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    }
}

// The migrations went through, and the bridge stopped before it wrote the file again.
#[test]
fn a_start_after_a_stop_during_the_migration_still_cleans_the_file() {
    let folder = Folder::new("migrate-stopped");
    let connection = database_at(&folder, 13);
    refusals_saved_often(&connection);
    // A later entry with a new table can write over the freed pages before the start does.
    let last = (MIGRATIONS.iter())
        .rposition(|migration| migration.contains("file_rewrite_due"))
        .expect("an entry that deletes stored rows");
    for (applied, migration) in MIGRATIONS.iter().enumerate().take(last + 1).skip(13) {
        connection.execute_batch(migration).unwrap();
        let version = i64::try_from(applied + 1).unwrap();
        connection
            .pragma_update(None, "user_version", version)
            .unwrap();
    }
    drop(connection);
    assert_ne!(names_left(&folder), 0);
    let _store = Store::open(&folder.database()).unwrap();
    assert_eq!(names_left(&folder), 0);
}

#[test]
fn a_database_loses_the_two_soopy_settings_and_keeps_their_lines_of_the_history() {
    let folder = Folder::new("migrate-soopy-settings");
    let entry = (MIGRATIONS.iter())
        .position(|migration| migration.contains("'soopy.enabled'"))
        .expect("an entry deletes soopy.enabled");
    let connection = database_at(&folder, entry);
    connection
        .execute_batch(
            "INSERT INTO settings (key, value) VALUES ('commands.prefix', '?'),
             ('soopy.enabled', 'true'), ('soopy.prefix', '.'), ('commands.fun', 'false');
             INSERT INTO history (at, member, setting, old, new)
             VALUES (1700000000, 7, 'soopy.prefix', '-', '.');",
        )
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.settings().unwrap(),
        [("commands.fun", "false"), ("commands.prefix", "?")]
            .map(|(key, value)| (key.to_string(), value.to_string()))
    );
    let change = Change {
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        member: member(7),
        setting: "soopy.prefix".into(),
        old: Some("-".into()),
        new: Some(".".into()),
    };
    assert_eq!(store.history(10).unwrap(), [change]);
    drop(store);
    let connection = Connection::open(folder.database()).unwrap();
    let due: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name = 'file_rewrite_due'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(due, 0);
}
