use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde_json::{Value, json};

use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{Fetch, PlayerUuid, ProfileId};
use crate::store::tests::Folder;

pub(super) const APPLE: &str = "22222222222222222222222222222222";
pub(super) const PEAR: &str = "33333333333333333333333333333333";

pub(super) fn file(folder: &Folder) -> PathBuf {
    folder.0.join("player-history.db")
}

// Seconds after a fixed time.
pub(super) fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
}

pub(super) const FOREVER: Setting<PlayerHistoryKeep> = Setting {
    value: PlayerHistoryKeep::Forever,
    source: Source::Default,
};

pub(super) fn open(folder: &Folder) -> PlayerHistory {
    PlayerHistory::open(&file(folder), &FOREVER, at(0), drop).unwrap()
}

pub(super) fn profile(id: &str) -> ProfileId {
    ProfileId::parse(id).unwrap()
}

pub(super) fn answer(fetch: Fetch, body: &str, at: SystemTime) -> PlayerHistoryEntry {
    PlayerHistoryEntry::Answer {
        fetch,
        body: body.into(),
        at,
    }
}

// The answer about a player with so many commissions.
pub(super) fn commissions(player: PlayerUuid, count: u64, at: SystemTime) -> PlayerHistoryEntry {
    let body = json!({"success": true, "player": {"achievements": {"commissions": count}}});
    answer(Fetch::Player(player), &body.to_string(), at)
}

// An answer about a player with numbers that do not compress well. A record of it takes about 40 KB.
pub(super) fn large(player: PlayerUuid, seed: u64, at: SystemTime) -> PlayerHistoryEntry {
    let body = json!({"success": true, "player": {"numbers": noise(seed)}});
    answer(Fetch::Player(player), &body.to_string(), at)
}

pub(super) fn noise(seed: u64) -> Vec<u64> {
    let mut number = seed + 1;
    std::iter::repeat_with(|| {
        number = number
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        number
    })
    .take(4_000)
    .collect()
}

fn profiles(player: PlayerUuid, profiles: &[(&str, u64)]) -> String {
    let profiles: Vec<Value> = (profiles.iter())
        .map(|(id, experience)| {
            let member = json!({"leveling": {"experience": experience}});
            json!({"profile_id": id, "members": {player.as_str(): member}})
        })
        .collect();
    json!({"success": true, "profiles": profiles}).to_string()
}

pub(super) fn total(coins: f64, at: SystemTime) -> NetworthTotal {
    NetworthTotal {
        player: STEVE,
        profile: profile(APPLE),
        at,
        total: coins,
        bank: true,
        museum: false,
    }
}

pub(super) fn write(history: &mut PlayerHistory, entry: PlayerHistoryEntry, now: SystemTime) {
    history.write(&entry, now, u64::MAX).expect("data").unwrap();
}

fn save(history: &mut PlayerHistory, entry: PlayerHistoryEntry) {
    write(history, entry, at(0));
}

type Row = (String, Option<String>, Option<String>, i64, i64);

// The rows with their times as the seconds of at, in the order that they came.
pub(super) fn rows(folder: &Folder) -> Vec<Row> {
    let connection = Connection::open(file(folder)).unwrap();
    let mut statement = connection
        .prepare(
            "SELECT kind, player, profile, first_at - 1700000000, last_at - 1700000000
             FROM player_reads ORDER BY id",
        )
        .unwrap();
    let rows = statement.query_map([], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ))
    });
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

fn row(kind: &str, player: Option<PlayerUuid>, profile: Option<&str>, times: [i64; 2]) -> Row {
    let player = player.map(|player| player.as_str().to_string());
    let profile = profile.map(String::from);
    (kind.into(), player, profile, times[0], times[1])
}

fn data(folder: &Folder) -> Vec<Value> {
    let connection = Connection::open(file(folder)).unwrap();
    let mut statement = connection
        .prepare("SELECT data FROM player_reads ORDER BY id")
        .unwrap();
    let blobs = statement.query_map([], |row| row.get::<_, Vec<u8>>(0));
    (blobs.unwrap())
        .map(|blob| serde_json::from_slice(&zstd::decode_all(&*blob.unwrap()).unwrap()).unwrap())
        .collect()
}

// The time, the total, and whether it counts the bank and the museum.
pub(super) fn networths(folder: &Folder) -> Vec<(i64, f64, bool, bool)> {
    let connection = Connection::open(file(folder)).unwrap();
    let mut statement = connection
        .prepare("SELECT at - 1700000000, total, bank, museum FROM networths ORDER BY at")
        .unwrap();
    let rows = statement.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    });
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

fn pragma(folder: &Folder, name: &str) -> i64 {
    let connection = Connection::open(file(folder)).unwrap();
    connection
        .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_new_file_can_shrink_and_only_the_bridge_user_can_read_it() {
    let folder = Folder::new("history-new");
    drop(open(&folder));
    // 2 is INCREMENTAL.
    assert_eq!(pragma(&folder, "auto_vacuum"), 2);
    // HYPH in ASCII.
    assert_eq!(pragma(&folder, "application_id"), 0x4859_5048);
    let mode = std::fs::metadata(file(&folder))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

// As SCHEMA in src/store/schema_tests.rs.
#[test]
fn the_starting_schema_stays_as_released() {
    let folder = Folder::new("history-schema");
    drop(open(&folder));
    let connection = Connection::open(file(&folder)).unwrap();
    let mut statement = connection
        .prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
        .unwrap();
    let without_comments = |sql: String| {
        let lines = sql.lines().map(|line| line.split("--").next().unwrap());
        let words: Vec<&str> = lines.flat_map(str::split_whitespace).collect();
        words.join(" ")
    };
    let schema: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|sql| without_comments(sql.unwrap()))
        .collect();
    assert_eq!(
        schema,
        [
            "CREATE TABLE networths ( player TEXT NOT NULL, profile TEXT NOT NULL, at INTEGER NOT NULL, total REAL NOT NULL, bank INTEGER NOT NULL, museum INTEGER NOT NULL, PRIMARY KEY (player, profile, at) ) STRICT",
            "CREATE TABLE player_reads ( id INTEGER PRIMARY KEY, kind TEXT NOT NULL, player TEXT, profile TEXT, first_at INTEGER NOT NULL, last_at INTEGER NOT NULL, data BLOB NOT NULL ) STRICT",
            "CREATE INDEX player_reads_age ON player_reads (last_at)",
            "CREATE INDEX player_reads_of ON player_reads (kind, profile, player, last_at)",
        ]
    );
    assert_eq!(pragma(&folder, "user_version"), 1);
}

#[test]
fn each_kind_of_answer_is_in_the_file_after_a_restart() {
    let folder = Folder::new("history-kinds");
    let mut history = open(&folder);
    let museum = json!({"success": true, "members": {STEVE.as_str(): {"value": 5}}});
    let garden = json!({"success": true, "garden": {"garden_experience": 5}});
    let player = json!({"success": true, "player": {"karma": 5}});
    let both = profiles(STEVE, &[(APPLE, 100), (PEAR, 200)]);
    for (fetch, body, seconds) in [
        (Fetch::Profiles(STEVE), both, 1),
        (Fetch::Player(STEVE), player.to_string(), 2),
        (Fetch::Museum(profile(APPLE)), museum.to_string(), 3),
        (Fetch::Garden(profile(APPLE)), garden.to_string(), 4),
    ] {
        save(&mut history, answer(fetch, &body, at(seconds)));
    }
    drop(history);
    drop(open(&folder));
    assert_eq!(
        rows(&folder),
        [
            row("profile", Some(STEVE), Some(APPLE), [1, 1]),
            row("profile", Some(STEVE), Some(PEAR), [1, 1]),
            row("player", Some(STEVE), None, [2, 2]),
            row("museum", None, Some(APPLE), [3, 3]),
            row("garden", None, Some(APPLE), [4, 4]),
        ]
    );
    let one = |id, experience| {
        serde_json::from_str::<Value>(&profiles(STEVE, &[(id, experience)])).unwrap()
    };
    assert_eq!(
        data(&folder),
        [one(APPLE, 100), one(PEAR, 200), player, museum, garden]
    );
}

#[test]
fn an_answer_without_data_writes_nothing() {
    let folder = Folder::new("history-no-data");
    let mut history = open(&folder);
    let entry = answer(
        Fetch::Player(STEVE),
        r#"{"success":true,"player":null}"#,
        at(1),
    );
    assert!(history.write(&entry, at(1), u64::MAX).is_none());
    assert_eq!(rows(&folder), []);
}

#[test]
fn an_unchanged_read_moves_the_time_of_the_record_and_a_changed_one_adds_a_record() {
    let folder = Folder::new("history-unchanged");
    let mut history = open(&folder);
    // The float changes in its last digit when serde_json reads and writes it, so only two texts
    // compare as equal.
    let body = r#"{"success":true,"player":{"a":1,"b":{"c":[1,2],"d":11.0000871091152019}}}"#;
    let reordered = r#"{"player":{"b":{"d":11.0000871091152019,"c":[1,2]},"a":1},"success":true}"#;
    let changed = r#"{"success":true,"player":{"a":2,"b":{"c":[1,2],"d":11.0000871091152019}}}"#;
    let other_order =
        r#"{"success":true,"player":{"a":2,"b":{"c":[2,1],"d":11.0000871091152019}}}"#;
    let steve = |times| row("player", Some(STEVE), None, times);
    let mut reads = |body, seconds| {
        save(
            &mut history,
            answer(Fetch::Player(STEVE), body, at(seconds)),
        );
        rows(&folder)
    };
    assert_eq!(reads(body, 10), [steve([10, 10])]);
    assert_eq!(reads(body, 20), [steve([10, 20])]);
    assert_eq!(reads(reordered, 30), [steve([10, 30])]);
    assert_eq!(reads(changed, 40), [steve([10, 30]), steve([40, 40])]);
    // A list in another order is other data.
    let three = [steve([10, 30]), steve([40, 40]), steve([50, 50])];
    assert_eq!(reads(other_order, 50), three);
    // Only the newest record counts, so an earlier state gets a record of its own.
    let four = [three.as_slice(), &[steve([60, 60])]].concat();
    assert_eq!(reads(body, 60), four);
}

#[test]
fn a_read_is_compared_with_the_same_kind_player_and_profile_only() {
    let folder = Folder::new("history-others");
    let mut history = open(&folder);
    let shared = r#"{"success":true,"members":{"a":{}},"garden":{},"player":{}}"#;
    let fetches = || {
        [
            Fetch::Player(STEVE),
            Fetch::Player(ALEX),
            Fetch::Museum(profile(APPLE)),
            Fetch::Museum(profile(PEAR)),
            Fetch::Garden(profile(APPLE)),
        ]
    };
    for seconds in [1, 2] {
        for fetch in fetches() {
            save(&mut history, answer(fetch, shared, at(seconds)));
        }
    }
    assert_eq!(
        rows(&folder),
        [
            row("player", Some(STEVE), None, [1, 2]),
            row("player", Some(ALEX), None, [1, 2]),
            row("museum", None, Some(APPLE), [1, 2]),
            row("museum", None, Some(PEAR), [1, 2]),
            row("garden", None, Some(APPLE), [1, 2]),
        ]
    );
}

#[test]
fn the_first_total_of_the_same_data_stays_until_one_counts_more() {
    let folder = Folder::new("history-networths");
    let mut history = open(&folder);
    let mut save = |total| save(&mut history, PlayerHistoryEntry::Networth(total));
    // The item prices moved in between.
    save(total(5.5, at(1)));
    save(total(6.5, at(1)));
    assert_eq!(networths(&folder), [(1, 5.5, true, false)]);
    // The museum could not be read for the first one, and later not again.
    let museum = |coins| NetworthTotal {
        museum: true,
        ..total(coins, at(1))
    };
    save(museum(7.5));
    save(total(8.5, at(1)));
    save(museum(9.5));
    assert_eq!(networths(&folder), [(1, 7.5, true, true)]);
    save(total(8.5, at(2)));
    assert_eq!(
        networths(&folder),
        [(1, 7.5, true, true), (2, 8.5, true, false)]
    );
}

#[test]
fn a_failed_write_reports_its_error_and_keeps_nothing_of_the_answer() {
    let folder = Folder::new("history-no-journal");
    let mut history = open(&folder);
    // SQLite cannot create its journal where a folder has the journal's name.
    let journal = folder.0.join("player-history.db-journal");
    std::fs::create_dir(&journal).unwrap();
    let entry = commissions(STEVE, 1, at(1));
    let err = history.write(&entry, at(1), u64::MAX).unwrap().unwrap_err();
    assert_eq!(err.to_string(), "disk I/O error");
    std::fs::remove_dir(&journal).unwrap();
    assert_eq!(rows(&folder), []);
    save(&mut history, entry);
    assert_eq!(rows(&folder).len(), 1);
}

// Each error, and that the file stays as it was.
#[test]
fn a_file_that_cannot_be_used_stays_as_it_is() {
    let folder = Folder::new("history-refused");
    let refused = || {
        let before = std::fs::read(file(&folder)).unwrap();
        let err = PlayerHistory::open(&file(&folder), &FOREVER, at(0), drop).unwrap_err();
        assert!(before == std::fs::read(file(&folder)).unwrap(), "{err}");
        std::fs::remove_file(file(&folder)).unwrap();
        err.to_string()
    };
    std::fs::write(file(&folder), "no database at all".repeat(100)).unwrap();
    assert_eq!(
        refused(),
        "player-history.db is damaged. SQLite says `file is not a database`. Move it away and \
         restart, and Hybridge makes a new one"
    );

    // The header is whole, and the tables are not.
    save(&mut open(&folder), commissions(STEVE, 1, at(1)));
    let mut bytes = std::fs::read(file(&folder)).unwrap();
    bytes[4096..].fill(0xff);
    std::fs::write(file(&folder), bytes).unwrap();
    assert_eq!(
        refused(),
        "player-history.db is damaged. SQLite says `database disk image is malformed`. Move it \
         away and restart, and Hybridge makes a new one"
    );

    let marked = |mark: &str| {
        drop(open(&folder));
        let connection = Connection::open(file(&folder)).unwrap();
        connection.execute_batch(mark).unwrap();
    };
    marked("PRAGMA user_version = 2");
    assert_eq!(
        refused(),
        "player-history.db has schema version 2, but this Hybridge knows only up to 1, so start \
         the newer Hybridge that wrote it"
    );
    marked("PRAGMA application_id = 5");
    assert_eq!(
        refused(),
        "player-history.db belongs to another program, whose application ID is 5. Move it away \
         and restart, and Hybridge makes a new one"
    );

    std::fs::create_dir(file(&folder)).unwrap();
    let err = PlayerHistory::open(&file(&folder), &FOREVER, at(0), drop).unwrap_err();
    assert_eq!(
        err.to_string(),
        "cannot open player-history.db. The system says `Is a directory (os error 21)`. Check the \
         permissions of the file, then restart"
    );
}
