use super::tests::Folder;
use super::*;

// The schema of a fresh database. A database keeps the schema that it was made with, so after a
// release a changed entry of MIGRATIONS would leave the older databases on another schema at the
// same version. A change then comes as a new entry, and this snapshot changes with it.
const SCHEMA: [&str; 28] = [
    "CREATE TABLE approvals ( channel INTEGER NOT NULL, message INTEGER NOT NULL, officer INTEGER NOT NULL, command TEXT NOT NULL, player_uuid TEXT ) STRICT",
    "CREATE TABLE bans ( uuid TEXT NOT NULL PRIMARY KEY, reason TEXT NOT NULL, officer INTEGER NOT NULL, at INTEGER NOT NULL, until INTEGER ) STRICT",
    "CREATE TABLE been_in_guild (id INTEGER PRIMARY KEY CHECK (id = 1)) STRICT",
    "CREATE TABLE bridge_server (id INTEGER PRIMARY KEY CHECK (id = 1), server INTEGER NOT NULL) STRICT",
    "CREATE TABLE departures ( uuid TEXT NOT NULL, at INTEGER NOT NULL, kicked INTEGER NOT NULL, officer INTEGER, kicker TEXT, reason TEXT ) STRICT",
    "CREATE TABLE given_join_roles ( uuid TEXT NOT NULL, role INTEGER NOT NULL, PRIMARY KEY (uuid, role) ) STRICT",
    "CREATE TABLE history ( id INTEGER PRIMARY KEY, at INTEGER NOT NULL, member INTEGER NOT NULL, setting TEXT NOT NULL, old TEXT, new TEXT ) STRICT",
    "CREATE TABLE inactivity ( member INTEGER PRIMARY KEY, reason TEXT NOT NULL, until INTEGER NOT NULL ) STRICT",
    "CREATE TABLE invites ( uuid TEXT NOT NULL PRIMARY KEY, officer INTEGER NOT NULL, rank TEXT, until INTEGER NOT NULL ) STRICT",
    "CREATE TABLE join_dates (uuid TEXT NOT NULL PRIMARY KEY, joined INTEGER NOT NULL, celebrated INTEGER) STRICT",
    "CREATE TABLE last_seen (uuid TEXT NOT NULL PRIMARY KEY, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE limit_uses (officer INTEGER NOT NULL, action TEXT NOT NULL, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE link_notices (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT",
    "CREATE TABLE link_refusals (uuid TEXT NOT NULL PRIMARY KEY, discord INTEGER NOT NULL, named TEXT) STRICT",
    "CREATE TABLE links (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL) STRICT",
    "CREATE TABLE microsoft_token (id INTEGER PRIMARY KEY CHECK (id = 1), token TEXT NOT NULL) STRICT",
    "CREATE TABLE motd_schedule ( id INTEGER PRIMARY KEY CHECK (id = 1), lines TEXT NOT NULL, start_at INTEGER NOT NULL, end_at INTEGER, officer INTEGER NOT NULL, previous TEXT ) STRICT",
    "CREATE TABLE mutes (uuid TEXT NOT NULL PRIMARY KEY, until INTEGER NOT NULL) STRICT",
    "CREATE TABLE offers ( member INTEGER PRIMARY KEY, uuid TEXT NOT NULL, until INTEGER NOT NULL, dm_channel INTEGER, dm_message INTEGER ) STRICT",
    "CREATE TABLE player_names (uuid TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL) STRICT",
    "CREATE TABLE rank_rules (rank TEXT NOT NULL PRIMARY KEY COLLATE NOCASE, experience INTEGER, days INTEGER, level INTEGER) STRICT",
    "CREATE TABLE rank_run (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL) STRICT",
    "CREATE TABLE role_commands ( role INTEGER NOT NULL, command TEXT NOT NULL, PRIMARY KEY (role, command) ) STRICT",
    "CREATE TABLE role_permissions (role INTEGER PRIMARY KEY, rank_ceiling TEXT, place INTEGER NOT NULL) STRICT",
    "CREATE TABLE settings (key TEXT NOT NULL PRIMARY KEY, value TEXT NOT NULL) STRICT",
    "CREATE TABLE sign_up ( id INTEGER PRIMARY KEY CHECK (id = 1), channel INTEGER NOT NULL, message INTEGER NOT NULL ) STRICT",
    "CREATE TABLE skyblock_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL) STRICT",
    "CREATE TABLE waitlist (place INTEGER PRIMARY KEY, member INTEGER NOT NULL) STRICT",
];

#[test]
fn the_starting_schema_stays_as_released() {
    let folder = Folder::new("schema");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    let mut statement = connection
        .prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
        .unwrap();
    let schema: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|sql| {
            sql.unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(schema, SCHEMA);
}
