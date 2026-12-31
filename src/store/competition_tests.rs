use super::database_tests::backups;
use super::migration_tests::{TOKEN, database_at};
use super::tests::{Folder, kept, save};
use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{ColeweightGain, Competition, CompetitionChange, MessageRef, Stage};

fn day(day: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(day * 86_400)
}

fn planned(id: u64, name: &str) -> Competition {
    Competition {
        id,
        name: name.into(),
        first: day(19_700),
        last: day(19_706),
        sign_up_until: None,
        first_set: day(19_698),
        stage: Stage::Planned,
        sign_ups: [].into(),
        removed_players: [].into(),
        card: None,
        post_due: true,
        line_due: Some(day(19_699)),
        standings: vec![],
        unread: 0,
    }
}

fn written(competition: &Competition) -> Part {
    Part::Competitions(CompetitionChange::Written(competition.clone()))
}

#[test]
fn a_competition_survives_a_restart_with_its_sign_ups_its_card_and_its_result() {
    let folder = Folder::new("competitions");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).competitions, []);
    let next = planned(1_700_000_002, "Winter Rush");
    save(&store, written(&planned(1_700_000_001, "Autumn")));
    save(&store, written(&next));
    let running = Competition {
        name: "Autumn Dig".into(),
        last: day(19_708),
        sign_up_until: Some(day(19_702)),
        stage: Stage::Running,
        sign_ups: [STEVE].into(),
        removed_players: [ALEX].into(),
        card: Some(MessageRef {
            channel: NonZeroU64::new(42).unwrap(),
            message: NonZeroU64::new(1_234_567_890_123_456_789).unwrap(),
        }),
        post_due: false,
        ..planned(1_700_000_001, "Autumn")
    };
    // A save of one competition replaces only that one.
    save(&store, written(&running));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).competitions, [running.clone(), next.clone()]);
    let ended = Competition {
        stage: Stage::Ended,
        sign_ups: [ALEX].into(),
        card: None,
        line_due: None,
        standings: vec![(ALEX, 12.25)],
        unread: 1,
        ..running
    };
    save(&store, written(&ended));
    assert_eq!(kept(&store).competitions, [ended, next]);
}

#[test]
fn a_removed_competition_leaves_nothing() {
    let folder = Folder::new("competitions-removed");
    let store = Store::open(&folder.database()).unwrap();
    let with_members = |id| Competition {
        sign_ups: [STEVE].into(),
        removed_players: [ALEX].into(),
        standings: vec![(STEVE, 1.0)],
        ..planned(id, "Winter Rush")
    };
    for id in 1..=3 {
        save(&store, written(&with_members(id)));
    }
    save(
        &store,
        Part::Competitions(CompetitionChange::Removed(vec![1, 3])),
    );
    assert_eq!(kept(&store).competitions, [with_members(2)]);
    // A new competition with an old ID has none of the old members.
    save(&store, written(&planned(1, "Spring")));
    assert_eq!(
        kept(&store).competitions,
        [planned(1, "Spring"), with_members(2)]
    );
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
