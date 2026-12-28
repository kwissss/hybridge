use std::os::unix::fs::PermissionsExt;

use super::database_tests::backups;
use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::STEVE;
use crate::bridge::{
    Ban, BanCard, ColeweightChange, ColeweightGain, Dice, DiceCount, GracePeriod, InactivityGrace,
    InactivityNotice, MessageRef, RankRule, SkyBlockLevel,
};

// A database as a release with the first entries of MIGRATIONS left it.
pub(super) fn database_at(folder: &Folder, version: usize) -> Connection {
    let connection = Connection::open(folder.database()).unwrap();
    for migration in &MIGRATIONS[..version] {
        connection.execute_batch(migration).unwrap();
    }
    connection
        .pragma_update(None, "user_version", i64::try_from(version).unwrap())
        .unwrap();
    connection
}

fn version_of(connection: &Connection) -> i64 {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

fn token_of(connection: &Connection) -> String {
    connection
        .query_row("SELECT token FROM microsoft_token", [], |row| row.get(0))
        .unwrap()
}

pub(super) const TOKEN: &str = "INSERT INTO microsoft_token (id, token) VALUES (1, 'kept')";

#[test]
fn a_database_of_the_starting_schema_keeps_its_values_and_has_no_announced_version() {
    let folder = Folder::new("migrate-announced-version");
    let connection = database_at(&folder, 1);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO settings (key, value) VALUES ('commands.prefix', '?');
             INSERT INTO skyblock_version (id, version) VALUES (1, '0.28.0.12');
             INSERT INTO bans (uuid, reason, officer, at, left_to_officer, place)
             VALUES ('{}', 'griefing', 7, 0, 0, 0);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    assert_eq!(
        store.settings().unwrap(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    let state = kept(&store);
    assert_eq!(state.skyblock_version.as_deref(), Some("0.28.0.12"));
    assert_eq!(
        state.bans,
        [Ban {
            uuid: STEVE,
            reason: "griefing".into(),
            officer: member(7),
            at: UNIX_EPOCH,
            until: None,
            left_to_officer: false,
        }]
    );
    assert_eq!(state.announced_version, None);
    save(&store, Part::AnnouncedVersion(Some("0.1.4".into())));
    assert_eq!(kept(&store).announced_version.as_deref(), Some("0.1.4"));
}

#[test]
fn a_database_of_version_2_keeps_its_values_and_has_no_left_server() {
    let folder = Folder::new("migrate-left-server");
    let connection = database_at(&folder, 2);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO settings (key, value) VALUES ('discord.guild_channel', '42');
             INSERT INTO bridge_server (id, server) VALUES (1, 800);
             INSERT INTO announced_version (id, version) VALUES (1, '0.1.3');"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    assert_eq!(
        store.settings().unwrap(),
        [("discord.guild_channel".to_string(), "42".to_string())]
    );
    let state = kept(&store);
    assert_eq!(state.bridge_server, Some(member(800)));
    assert_eq!(state.announced_version.as_deref(), Some("0.1.3"));
    assert_eq!(state.left_server, None);
    save(&store, Part::LeftServer(Some(member(800))));
    assert_eq!(kept(&store).left_server, Some(member(800)));
    assert_eq!(backups(&folder), ["hybridge.db.v2.bak"]);
}

#[test]
fn a_database_of_version_3_keeps_its_values_and_has_no_rank_holds() {
    let folder = Folder::new("migrate-rank-holds");
    let connection = database_at(&folder, 3);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO left_server (id, server) VALUES (1, 800);
             INSERT INTO rank_rules (rank, experience, place) VALUES ('Elite', 50000, 0);
             INSERT INTO skyblock_levels (uuid, level, at) VALUES ('{}', 234, 0);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    assert_eq!(state.left_server, Some(member(800)));
    assert_eq!(
        state.rank_rules,
        [RankRule {
            rank: "Elite".into(),
            experience: Some(50_000),
            days: None,
            level: None,
            global_place: None,
        }]
    );
    assert_eq!(
        state.skyblock_levels,
        [SkyBlockLevel {
            uuid: STEVE,
            level: 234,
            at: UNIX_EPOCH,
        }]
    );
    assert_eq!(state.rank_holds, []);
    let held = RowChanges {
        written: vec![STEVE],
        removed: vec![],
    };
    save(&store, Part::RankHolds(held));
    assert_eq!(kept(&store).rank_holds, [STEVE]);
    assert_eq!(backups(&folder), ["hybridge.db.v3.bak"]);
}

#[test]
fn a_database_of_version_4_keeps_its_bans_and_has_no_ban_cards() {
    let folder = Folder::new("migrate-ban-cards");
    let connection = database_at(&folder, 4);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO rank_holds (uuid) VALUES ('{0}');
             INSERT INTO bans (uuid, reason, officer, at, left_to_officer, place)
             VALUES ('{0}', 'griefing', 7, 0, 1, 0);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    assert_eq!(state.rank_holds, [STEVE]);
    assert_eq!(
        state.bans,
        [Ban {
            uuid: STEVE,
            reason: "griefing".into(),
            officer: member(7),
            at: UNIX_EPOCH,
            until: None,
            left_to_officer: true,
        }]
    );
    assert_eq!(state.ban_cards, []);
    let card = BanCard {
        uuid: STEVE,
        post: MessageRef {
            channel: member(43),
            message: member(5000),
        },
    };
    save(&store, Part::BanCards(vec![card.clone()]));
    assert_eq!(kept(&store).ban_cards, [card]);
    assert_eq!(backups(&folder), ["hybridge.db.v4.bak"]);
}

#[test]
fn a_database_of_version_5_keeps_its_values_and_has_no_inactivity_graces() {
    let folder = Folder::new("migrate-inactivity-graces");
    let connection = database_at(&folder, 5);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO inactivity (member, reason, until) VALUES (9, 'vacation', 1702592000);
             INSERT INTO ban_cards (uuid, channel, message) VALUES ('{}', 43, 5000);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    let end = UNIX_EPOCH + Duration::from_secs(1_702_592_000);
    assert_eq!(
        state.inactivity_notices,
        [InactivityNotice {
            member: member(9),
            reason: "vacation".into(),
            until: end,
        }]
    );
    assert_eq!(
        state.ban_cards,
        [BanCard {
            uuid: STEVE,
            post: MessageRef {
                channel: member(43),
                message: member(5000),
            },
        }]
    );
    assert_eq!(state.inactivity_graces, []);
    let grace = InactivityGrace {
        member: member(9),
        until: end,
    };
    save(&store, Part::InactivityGraces(vec![grace.clone()]));
    assert_eq!(kept(&store).inactivity_graces, [grace]);
    assert_eq!(backups(&folder), ["hybridge.db.v5.bak"]);
}

#[test]
fn a_database_of_version_6_keeps_its_values_and_has_no_dice_stats() {
    let folder = Folder::new("migrate-dice-stats");
    let connection = database_at(&folder, 6);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO inactivity_graces (member, until) VALUES (9, 1702592000);
             INSERT INTO rank_holds (uuid) VALUES ('{}');",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    assert_eq!(
        state.inactivity_graces,
        [InactivityGrace {
            member: member(9),
            until: UNIX_EPOCH + Duration::from_secs(1_702_592_000),
        }]
    );
    assert_eq!(state.rank_holds, [STEVE]);
    assert_eq!(state.dice_stats, []);
    let count = DiceCount {
        uuid: STEVE,
        dice: Dice::High,
        rolls: 12,
        sixes: 1,
        sevens: 0,
        dry: 3,
        longest_dry: 8,
        win_streak: 0,
        longest_win_streak: 1,
    };
    let changes = RowChanges {
        written: vec![count.clone()],
        removed: vec![],
    };
    save(&store, Part::DiceStats(changes));
    assert_eq!(kept(&store).dice_stats, [count]);
    assert_eq!(backups(&folder), ["hybridge.db.v6.bak"]);
}

// Version 7 is the one of release 0.1.7.
#[test]
fn a_database_of_version_7_keeps_its_rank_rules_and_has_no_global_places() {
    let folder = Folder::new("migrate-global-places");
    let connection = database_at(&folder, 7);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO rank_rules (rank, experience, days, level, place)
             VALUES ('Elite', 50000, 30, 240, 1), ('Member', NULL, NULL, NULL, 0);"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let member = RankRule {
        rank: "Member".into(),
        ..RankRule::default()
    };
    let elite = RankRule {
        rank: "Elite".into(),
        experience: Some(50_000),
        days: Some(30),
        level: Some(240),
        global_place: None,
    };
    assert_eq!(kept(&store).rank_rules, [member.clone(), elite.clone()]);
    let placed = RankRule {
        global_place: Some(5_000),
        ..elite
    };
    let rules = vec![member, placed];
    save(&store, Part::RankRules(rules.clone()));
    assert_eq!(kept(&store).rank_rules, rules);
    assert_eq!(backups(&folder), ["hybridge.db.v7.bak"]);
}

#[test]
fn a_migration_first_keeps_a_private_copy_of_the_old_database() {
    let folder = Folder::new("backup");
    let connection = database_at(&folder, 1);
    connection.execute_batch(TOKEN).unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("after the migration");
    drop(store);
    assert_eq!(backups(&folder), ["hybridge.db.v1.bak"]);
    let backup = folder.0.join("hybridge.db.v1.bak");
    let mode = std::fs::metadata(&backup).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let copy = Connection::open(&backup).unwrap();
    assert_eq!(version_of(&copy), 1);
    assert_eq!(token_of(&copy), "kept");
}

#[test]
fn a_database_of_version_8_keeps_its_values_and_has_no_coleweight_history() {
    let folder = Folder::new("migrate-coleweight");
    let connection = database_at(&folder, 8);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO settings (key, value) VALUES ('coleweight.enabled', 'true');
             INSERT INTO rank_run (id, at) VALUES (1, 1700000000);
             INSERT INTO rank_rules (rank, global_place, place) VALUES ('Elite', 5000, 0);
             INSERT INTO dice_stats (uuid, dice, rolls, sixes, sevens, dry, longest_dry)
             VALUES ('{}', 'high', 3, 1, 0, 2, 2);",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(state.last_rank_run, Some(at));
    assert_eq!(state.rank_rules[0].global_place, Some(5_000));
    assert_eq!(state.dice_stats[0].rolls, 3);
    let history = state.coleweight;
    assert_eq!((history.last_round, history.costs), (None, None));
    assert_eq!(history.profiles, []);
    assert_eq!(history.gains, []);
    assert_eq!(history.places, []);
    save(
        &store,
        Part::Coleweight(ColeweightChange::Started(Some(at))),
    );
    assert_eq!(kept(&store).coleweight.last_round, Some(at));
    assert_eq!(backups(&folder), ["hybridge.db.v8.bak"]);
}

#[test]
fn a_database_of_version_10_keeps_its_gains_and_has_no_competitions() {
    let folder = Folder::new("migrate-competitions");
    let connection = database_at(&folder, 10);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO gains (uuid, measure, at, gain)
             VALUES ('{0}', 'coleweight', 1700000000, 2.5);
             INSERT INTO given_ranks (uuid, rank) VALUES ('{0}', 'Elite');",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    let gain = ColeweightGain {
        uuid: STEVE,
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        since: None,
        gain: 2.5,
    };
    assert_eq!(state.coleweight.gains, [gain]);
    assert_eq!(state.given_ranks.len(), 1);
    assert_eq!(state.competitions, []);
    assert_eq!(backups(&folder), ["hybridge.db.v10.bak"]);
}

#[test]
fn a_database_of_version_11_keeps_its_competitions_and_has_no_removed_players() {
    let folder = Folder::new("migrate-removed-players");
    let connection = database_at(&folder, 11);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO competitions (id, name, measure, first, last, first_set, stage,
             post_due, line_due, unread)
             VALUES (5, 'Winter Rush', 'coleweight', 0, 0, 0, 'running', 0, 0, 0);
             INSERT INTO competition_sign_ups (competition, uuid) VALUES (5, '{}');",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let [competition] = &kept(&store).competitions[..] else {
        panic!("one competition");
    };
    assert_eq!(competition.name, "Winter Rush");
    assert_eq!(competition.sign_ups, [STEVE].into());
    assert_eq!(competition.removed_players, [].into());
    assert_eq!(backups(&folder), ["hybridge.db.v11.bak"]);
}

#[test]
fn a_database_of_version_12_keeps_its_competitions_and_their_sign_ups_stay_open() {
    let folder = Folder::new("migrate-sign-up-until");
    let connection = database_at(&folder, 12);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO competitions (id, name, measure, first, last, first_set, stage,
             post_due, line_due, unread)
             VALUES (5, 'Winter Rush', 'coleweight', 0, 0, 0, 'running', 0, 0, 3);
             INSERT INTO competition_removed_players (competition, uuid) VALUES (5, '{}');",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let [competition] = &kept(&store).competitions[..] else {
        panic!("one competition");
    };
    assert_eq!(competition.name, "Winter Rush");
    assert_eq!(competition.unread, 3);
    assert_eq!(competition.removed_players, [STEVE].into());
    assert_eq!(competition.sign_up_until, None);
    assert_eq!(backups(&folder), ["hybridge.db.v12.bak"]);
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

// Version 8 is the one of release 0.1.8.
#[test]
fn a_database_of_version_9_keeps_its_rank_rules_and_has_no_grace_periods() {
    let folder = Folder::new("migrate-rank-graces");
    let connection = database_at(&folder, 9);
    connection
        .execute_batch(&format!(
            "{TOKEN};
             INSERT INTO rank_rules (rank, global_place, place) VALUES ('Elite', 5000, 0);
             INSERT INTO rank_holds (uuid) VALUES ('{}');",
            STEVE.as_str()
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("kept"));
    let state = kept(&store);
    let elite = RankRule {
        rank: "Elite".into(),
        global_place: Some(5_000),
        ..RankRule::default()
    };
    assert_eq!(state.rank_rules, [elite]);
    assert_eq!(state.rank_holds, [STEVE]);
    assert!(!state.ranks_adopted);
    assert_eq!(state.grace_periods, []);
    let grace = GracePeriod {
        uuid: STEVE,
        rank: "Elite".into(),
        place: 5_000,
        until: UNIX_EPOCH + Duration::from_secs(1_700_604_800),
        met: None,
    };
    let changes = RowChanges {
        written: vec![grace.clone()],
        removed: vec![],
    };
    save(&store, Part::GracePeriods(changes));
    assert_eq!(kept(&store).grace_periods, [grace]);
    assert_eq!(backups(&folder), ["hybridge.db.v9.bak"]);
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
