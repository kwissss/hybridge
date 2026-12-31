use rusqlite::params;

use super::database_tests::{application_id, backups};
use super::migration_tests::{TOKEN, database_at, token_of, version_of};
use super::tests::Folder;
use super::*;

// A database at version 0 gets no copy. The migration still must not write to the damaged file.
#[test]
fn a_damaged_database_at_an_older_version_stops_the_start_unchanged() {
    let folder = Folder::new("damaged-older");
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE notes (text TEXT PRIMARY KEY);
             CREATE TABLE tags (text TEXT PRIMARY KEY);
             INSERT INTO notes VALUES ('a');
             INSERT INTO tags VALUES ('b');",
        )
        .unwrap();
    // The two key indexes trade their pages, which leaves every page whole for the migration.
    let root = |index: &str| -> i64 {
        connection
            .query_row(
                "SELECT rootpage FROM sqlite_schema WHERE name = ?1",
                [index],
                |row| row.get(0),
            )
            .unwrap()
    };
    let notes = root("sqlite_autoindex_notes_1");
    let tags = root("sqlite_autoindex_tags_1");
    connection
        .pragma_update(None, "writable_schema", true)
        .unwrap();
    let swap = "UPDATE sqlite_schema SET rootpage = ?1 WHERE name = ?2";
    connection
        .execute(swap, params![tags, "sqlite_autoindex_notes_1"])
        .unwrap();
    connection
        .execute(swap, params![notes, "sqlite_autoindex_tags_1"])
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a damaged database opened");
    };
    assert!(matches!(err, OpenError::Damaged(_)), "{err}");
    assert_eq!(backups(&folder), Vec::<String>::new());
    let connection = Connection::open(folder.database()).unwrap();
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 0);
    let tables: i64 = connection
        .query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tables, 4);
}

// A table that the first entry creates late makes the entry fail after it has set the
// application ID and made tables.
#[test]
fn a_failed_migration_leaves_the_database_at_its_old_version() {
    let folder = Folder::new("failed-migration");
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE head_art (art TEXT);
             INSERT INTO head_art VALUES ('kept');",
        )
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("the migration ran over a table that it creates");
    };
    assert!(matches!(err, OpenError::Sqlite(_)), "{err}");
    assert_eq!(application_id(&folder), 0);
    let connection = Connection::open(folder.database()).unwrap();
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 0);
    let tables: Vec<String> = connection
        .prepare("SELECT name FROM sqlite_schema")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(tables, ["head_art"]);
    let art: String = connection
        .query_row("SELECT art FROM head_art", [], |row| row.get(0))
        .unwrap();
    assert_eq!(art, "kept");
}

#[test]
fn a_failed_copy_stops_the_start_before_the_migration() {
    let folder = Folder::new("backup-fails");
    let connection = database_at(&folder, 1);
    connection.execute_batch(TOKEN).unwrap();
    drop(connection);
    std::fs::create_dir(folder.0.join("hybridge.db.v1.bak")).unwrap();
    let Err(err) = Store::open(&folder.database()) else {
        panic!("the migration ran without a copy");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert!(
        err.to_string().starts_with(
            "cannot copy /config/hybridge.db to /config/hybridge.db.v1.bak before its schema \
             changes, so Hybridge did not change it: "
        ),
        "{err}"
    );
    let connection = Connection::open(folder.database()).unwrap();
    assert_eq!(version_of(&connection), 1);
    assert_eq!(token_of(&connection), "kept");
}

// Both entries are pending. The first one runs, and the second one fails over a table that it
// creates.
#[test]
fn a_failed_second_entry_also_takes_back_the_first() {
    let folder = Folder::new("failed-second-entry");
    let connection = database_at(&folder, 0);
    connection
        .execute_batch(
            "CREATE TABLE announced_version (text TEXT);
             INSERT INTO announced_version VALUES ('kept');",
        )
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("the migration ran over a table that it creates");
    };
    assert!(
        err.to_string()
            .contains("table announced_version already exists"),
        "{err}"
    );
    let connection = Connection::open(folder.database()).unwrap();
    assert_eq!(version_of(&connection), 0);
    let tables: Vec<String> = connection
        .prepare("SELECT name FROM sqlite_schema")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(tables, ["announced_version"]);
    let text: String = connection
        .query_row("SELECT text FROM announced_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(text, "kept");
}
