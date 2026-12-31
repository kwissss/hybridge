use std::os::unix::fs::PermissionsExt;

use opentelemetry::trace::Status;
use rusqlite::params;

use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::{STEVE, player_uuid};
use crate::bridge::{Ban, Change, Recommended};
use crate::telemetry::test_spans::{exporting, in_an_action, statuses};

#[test]
fn the_microsoft_token_is_replaced_and_kept() {
    let folder = Folder::new("token");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap(), None);
    store.save_microsoft_token("first");
    store.save_microsoft_token("second");
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("second"));
}

// A failed read that looked like no token would start a new login although a good token is
// stored.
#[test]
fn a_failed_read_of_the_microsoft_token_is_no_missing_token() {
    let folder = Folder::new("unreadable-token");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch("DROP TABLE microsoft_token")
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()).unwrap().microsoft_token() else {
        panic!("the Microsoft token read as missing");
    };
    assert_eq!(
        err.to_string(),
        "cannot read the Microsoft token from /config/hybridge.db: no such table: \
         microsoft_token. Start again, or restore the file from a backup if the error stays"
    );
}

#[test]
fn a_setting_change_keeps_the_value_and_a_history_row() {
    let folder = Folder::new("settings");
    let store = Store::open(&folder.database()).unwrap();
    let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let set = Change {
        at,
        member: member(42),
        setting: "discord.officer_channel".into(),
        old: None,
        new: Some("55".into()),
    };
    let reset = Change {
        at: at + Duration::from_secs(60),
        old: Some("55".into()),
        new: None,
        ..set.clone()
    };
    let prefix = Change {
        setting: "commands.prefix".into(),
        new: Some("?".into()),
        ..set.clone()
    };
    store.change_setting(&set).unwrap();
    store.change_setting(&prefix).unwrap();
    assert_eq!(
        store.settings().unwrap(),
        [
            ("commands.prefix".to_string(), "?".to_string()),
            ("discord.officer_channel".to_string(), "55".to_string()),
        ]
    );
    // A change of kept state leaves the settings alone.
    let rules = Change {
        setting: "rank rules".into(),
        old: Some("none".into()),
        new: Some("Member".into()),
        ..set.clone()
    };
    store.record_change(&rules).unwrap();
    store.change_setting(&reset).unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.settings().unwrap(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    assert_eq!(kept(&store).history, [reset, rules, prefix, set]);
}

#[test]
fn forgotten_settings_leave_without_a_history_row() {
    let folder = Folder::new("forgotten-settings");
    let store = Store::open(&folder.database()).unwrap();
    let set = |setting: &str, value: &str| Change {
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        member: member(42),
        setting: setting.into(),
        old: None,
        new: Some(value.into()),
    };
    let channel = set("discord.guild_channel", "55");
    let prefix = set("commands.prefix", "?");
    store.change_setting(&channel).unwrap();
    store.change_setting(&prefix).unwrap();
    store
        .forget_settings(&["discord.guild_channel", "discord.verified_role"])
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.settings().unwrap(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    assert_eq!(kept(&store).history, [prefix, channel]);
}

#[test]
fn a_refreshed_token_replaces_only_the_token_it_came_from() {
    let folder = Folder::new("token-refresh");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("old");
    store.replace_microsoft_token("old", "refreshed");
    assert_eq!(
        store.microsoft_token().unwrap().as_deref(),
        Some("refreshed")
    );
    // A /logout between the read and the refresh cleared the token.
    store.clear_microsoft_token();
    store.replace_microsoft_token("refreshed", "late");
    assert_eq!(store.microsoft_token().unwrap(), None);
}

#[test]
fn a_database_from_a_newer_version_stops_the_start() {
    let folder = Folder::new("newer");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    let known = MIGRATIONS.len();
    let newer = known + 1;
    connection
        .pragma_update(None, "user_version", i64::try_from(newer).unwrap())
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a newer database opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        format!(
            "/config/hybridge.db has schema version {newer}, but this Hybridge knows only up to \
             {known}, so start the newer Hybridge that wrote it"
        )
    );
}

pub(super) fn backups(folder: &Folder) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".bak"))
        .collect();
    names.sort();
    names
}

#[test]
fn a_fresh_or_current_database_gets_no_copy() {
    let folder = Folder::new("no-backup");
    drop(Store::open(&folder.database()).unwrap());
    drop(Store::open(&folder.database()).unwrap());
    assert_eq!(backups(&folder), Vec::<String>::new());
}

#[test]
fn only_the_bridge_user_can_read_the_database() {
    let folder = Folder::new("mode");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("secret");
    let mode = std::fs::metadata(folder.database())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_database_that_others_can_read_becomes_private() {
    let folder = Folder::new("restored-mode");
    drop(Store::open(&folder.database()).unwrap());
    let mode = |folder: &Folder| {
        std::fs::metadata(folder.database())
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    std::fs::set_permissions(folder.database(), std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(mode(&folder), 0o644);
    drop(Store::open(&folder.database()).unwrap());
    assert_eq!(mode(&folder), 0o600);
}

#[test]
fn a_failed_write_reports_its_error_and_keeps_nothing() {
    let folder = Folder::new("no-journal");
    let store = Store::open(&folder.database()).unwrap();
    let ban = Ban {
        uuid: STEVE,
        reason: "griefing".into(),
        officer: member(1),
        at: UNIX_EPOCH,
        until: None,
        left_to_officer: false,
    };
    // SQLite cannot create its journal where a folder has the journal's name.
    let journal = folder.0.join("hybridge.db-journal");
    std::fs::create_dir(&journal).unwrap();
    let Err(err) = store.save(&Part::Bans(vec![ban.clone()]), UNIX_EPOCH) else {
        panic!("a write went through without a journal");
    };
    assert_eq!(err.to_string(), "disk I/O error");
    std::fs::remove_dir(&journal).unwrap();
    assert_eq!(kept(&store).bans, []);
    save(&store, Part::Bans(vec![ban.clone()]));
    assert_eq!(kept(&store).bans, [ban]);
}

#[test]
fn a_failed_write_marks_its_action_and_the_event() {
    let folder = Folder::new("no-journal-in-a-trace");
    let store = Store::open(&folder.database()).unwrap();
    std::fs::create_dir(folder.0.join("hybridge.db-journal")).unwrap();
    let (exporter, _guard) = exporting();
    in_an_action(|| assert!(store.save(&Part::BeenInGuild(true), UNIX_EPOCH).is_err()));
    // SQLite's code SQLITE_IOERR_READ, with its text.
    let failed = Status::error("Error code 266: disk I/O error");
    assert_eq!(
        statuses(&exporter),
        [
            ("prepare_webhook".into(), failed.clone()),
            ("tick".into(), failed)
        ]
    );
}

// A save deletes the whole table and writes the core's state, so a start without the rows that
// it could not read would delete them.
#[test]
fn a_failed_read_stops_the_start() {
    let tables = [
        "links",
        "link_notices",
        "mutes",
        "last_seen",
        "bans",
        "ban_cards",
        "waitlist",
        "sign_up",
        "offers",
        "motd_schedule",
        "inactivity",
        "inactivity_graces",
        "limit_uses",
        "join_dates",
        "departures",
        "approvals",
        "player_names",
        "role_permissions",
        "role_commands",
        "given_join_roles",
        "waiting_role_removals",
        "rank_rules",
        "guild_ranks",
        "kept_guild",
        "kept_guild_members",
        "rank_run",
        "rank_holds",
        "ranks_adopted",
        "given_ranks",
        "grace_periods",
        "pending_demotions",
        "invites",
        "skyblock_version",
        "announced_version",
        "been_in_guild",
        "bridge_server",
        "left_server",
        "recommended_pressed",
        "mark_art",
        "head_art",
        "dice_stats",
        "history",
    ];
    for table in tables {
        let folder = Folder::new(&format!("unreadable-{table}"));
        drop(Store::open(&folder.database()).unwrap());
        let connection = Connection::open(folder.database()).unwrap();
        connection
            .execute_batch(&format!("DROP TABLE {table}"))
            .unwrap();
        drop(connection);
        let store = Store::open(&folder.database()).unwrap();
        assert!(store.kept(UNIX_EPOCH).is_err(), "{table} read as empty");
    }
    let folder = Folder::new("unreadable-settings");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    connection.execute_batch("DROP TABLE settings").unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()).unwrap().settings() else {
        panic!("the settings read as empty");
    };
    assert_eq!(
        err.to_string(),
        "cannot read the settings from /config/hybridge.db: no such table: settings. Start \
         again, or restore the file from a backup if the error stays"
    );
}

#[test]
fn a_damaged_database_stops_the_start() {
    let folder = Folder::new("damaged");
    let store = Store::open(&folder.database()).unwrap();
    let ban = |n: u64| Ban {
        uuid: player_uuid(&format!("{n:032x}")),
        reason: "griefing ".repeat(20),
        officer: member(1),
        at: UNIX_EPOCH,
        until: None,
        left_to_officer: false,
    };
    save(&store, Part::Bans((1..200).map(ban).collect()));
    drop(store);
    // The header and the schema on the first page stay whole, and a page of bans breaks.
    let mut bytes = std::fs::read(folder.database()).unwrap();
    bytes[4096 * 4..4096 * 4 + 300].fill(0xff);
    std::fs::write(folder.database(), bytes).unwrap();
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a damaged database opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        "/config/hybridge.db is damaged: database disk image is malformed. Restore it from a \
         backup"
    );
}

// The integrity check runs first, so its SQLite error must not read as damage.
#[test]
fn a_file_that_is_no_database_cannot_open() {
    let folder = Folder::new("no-database");
    std::fs::write(folder.database(), "not a database ".repeat(100)).unwrap();
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a file that is no database opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        "cannot open /config/hybridge.db: file is not a database"
    );
}

// Every page stays whole and in use, which quick_check accepts: only the index content no
// longer matches its table.
#[test]
fn an_index_that_does_not_match_its_table_stops_the_start() {
    let folder = Folder::new("index-mismatch");
    let store = Store::open(&folder.database()).unwrap();
    store
        .change_setting(&Change {
            at: UNIX_EPOCH,
            member: member(42),
            setting: "commands.prefix".into(),
            old: None,
            new: Some("?".into()),
        })
        .unwrap();
    save(&store, Part::RecommendedPressed(vec![Recommended::ApiKey]));
    drop(store);
    // The settings key index trades its pages with the index of another text key. Both hold
    // one entry, as quick_check counts the entries of an index.
    let connection = Connection::open(folder.database()).unwrap();
    let root = |index: &str| -> i64 {
        connection
            .query_row(
                "SELECT rootpage FROM sqlite_schema WHERE name = ?1",
                [index],
                |row| row.get(0),
            )
            .unwrap()
    };
    let settings = root("sqlite_autoindex_settings_1");
    let pressed = root("sqlite_autoindex_recommended_pressed_1");
    connection
        .pragma_update(None, "writable_schema", true)
        .unwrap();
    let swap = "UPDATE sqlite_schema SET rootpage = ?1 WHERE name = ?2";
    connection
        .execute(swap, params![pressed, "sqlite_autoindex_settings_1"])
        .unwrap();
    connection
        .execute(
            swap,
            params![settings, "sqlite_autoindex_recommended_pressed_1"],
        )
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a database with a wrong index opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        "/config/hybridge.db is damaged: row 1 missing from index \
         sqlite_autoindex_recommended_pressed_1; row 1 missing from index \
         sqlite_autoindex_settings_1. Restore it from a backup"
    );
}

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

fn application_id(folder: &Folder) -> i64 {
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .query_row("PRAGMA application_id", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_new_database_is_marked_as_hybridge() {
    let folder = Folder::new("application-id");
    drop(Store::open(&folder.database()).unwrap());
    // "HYBR" in ASCII.
    assert_eq!(application_id(&folder), 0x4859_4252);
    drop(Store::open(&folder.database()).unwrap());
}

#[test]
fn a_database_of_another_program_stops_the_start() {
    let folder = Folder::new("foreign");
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch("PRAGMA application_id = 1234; CREATE TABLE notes (text TEXT)")
        .unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a database of another program opened");
    };
    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(err);
    assert_eq!(
        err.to_string(),
        "/config/hybridge.db belongs to another program, whose application ID is 1234. Move it \
         away, and Hybridge makes a new one"
    );
    assert_eq!(application_id(&folder), 1234);
    let connection = Connection::open(folder.database()).unwrap();
    let tables: i64 = connection
        .query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tables, 1);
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
