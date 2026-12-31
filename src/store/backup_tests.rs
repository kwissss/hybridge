use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use opentelemetry::trace::Status;

use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::{ALEX, STEVE};
use crate::bridge::{Ban, Event};
use crate::telemetry::Traced;
use crate::telemetry::test_spans::{exporting, in_an_action, statuses};

fn files(folder: &Folder) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder.0.join("backups"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn ban(uuid: PlayerUuid) -> Ban {
    Ban {
        uuid,
        reason: "griefing".into(),
        officer: member(1),
        at: UNIX_EPOCH,
        until: None,
        left_to_officer: false,
        accounts: [].into(),
    }
}

#[test]
fn a_restored_backup_holds_the_state_of_its_day() {
    let folder = Folder::new("daily-backup");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("secret");
    save(&store, Part::Bans(vec![ban(STEVE)]));
    store.back_up("2026-12-24", 7).unwrap();
    save(&store, Part::Bans(vec![ban(ALEX)]));
    drop(store);
    let backup = folder.0.join("backups/hybridge-2026-12-24.db");
    std::fs::copy(backup, folder.database()).unwrap();
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bans, [ban(STEVE)]);
    assert_eq!(store.microsoft_token().unwrap().as_deref(), Some("secret"));
}

#[test]
fn only_the_bridge_user_can_read_the_backups() {
    let folder = Folder::new("daily-backup-mode");
    let store = Store::open(&folder.database()).unwrap();
    store.back_up("2026-12-24", 7).unwrap();
    assert_eq!(mode(&folder.0.join("backups")), 0o700);
    let backup = folder.0.join("backups/hybridge-2026-12-24.db");
    assert_eq!(mode(&backup), 0o600);
}

#[test]
fn the_oldest_backups_beyond_the_count_go_and_other_files_stay() {
    let folder = Folder::new("daily-backup-count");
    let store = Store::open(&folder.database()).unwrap();
    store.back_up("2026-12-29", 3).unwrap();
    for other in ["a copy.db", "hybridge-before-the-move.db", "hybridge.db"] {
        std::fs::write(folder.0.join("backups").join(other), "").unwrap();
    }
    for day in ["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"] {
        store.back_up(day, 3).unwrap();
    }
    assert_eq!(
        files(&folder),
        [
            "a copy.db",
            "hybridge-2026-12-31.db",
            "hybridge-2027-01-01.db",
            "hybridge-2027-01-02.db",
            "hybridge-before-the-move.db",
            "hybridge.db",
        ]
    );
    // A lower count takes effect with the next backup.
    store.back_up("2027-01-03", 1).unwrap();
    assert_eq!(
        files(&folder),
        [
            "a copy.db",
            "hybridge-2027-01-03.db",
            "hybridge-before-the-move.db",
            "hybridge.db",
        ]
    );
}

// The clock of the host was ahead for a while, so the oldest day in the names is the newest
// backup.
#[test]
fn a_new_backup_stays_beside_ones_of_later_days() {
    let folder = Folder::new("daily-backup-clock");
    let store = Store::open(&folder.database()).unwrap();
    for day in ["2031-01-01", "2031-01-02", "2026-12-24"] {
        store.back_up(day, 2).unwrap();
    }
    assert_eq!(
        files(&folder),
        ["hybridge-2026-12-24.db", "hybridge-2031-01-02.db"]
    );
}

// As many backups of later days as the count, from a clock that was ahead.
#[test]
fn new_backups_replace_ones_of_later_days_before_older_ones() {
    let folder = Folder::new("daily-backup-clock-back");
    let store = Store::open(&folder.database()).unwrap();
    for day in ["2031-01-01", "2031-01-02", "2031-01-03"] {
        store.back_up(day, 3).unwrap();
    }
    for (day, left) in [
        ("2026-12-24", ["2026-12-24", "2031-01-02", "2031-01-03"]),
        ("2026-12-25", ["2026-12-24", "2026-12-25", "2031-01-03"]),
        ("2026-12-26", ["2026-12-24", "2026-12-25", "2026-12-26"]),
        ("2026-12-27", ["2026-12-25", "2026-12-26", "2026-12-27"]),
    ] {
        store.back_up(day, 3).unwrap();
        assert_eq!(files(&folder), left.map(|day| format!("hybridge-{day}.db")));
    }
}

// The bridge asks for a backup at each start, and a start can come after the change that the
// backup is there to undo.
#[test]
fn a_day_that_has_its_backup_keeps_it() {
    let folder = Folder::new("daily-backup-again");
    let store = Store::open(&folder.database()).unwrap();
    save(&store, Part::Bans(vec![ban(STEVE)]));
    store.back_up("2026-12-24", 7).unwrap();
    store.back_up("2031-01-01", 7).unwrap();
    save(&store, Part::Bans(vec![ban(ALEX)]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    store.back_up("2026-12-24", 1).unwrap();
    assert_eq!(
        files(&folder),
        ["hybridge-2026-12-24.db", "hybridge-2031-01-01.db"]
    );
    drop(store);
    let backup = folder.0.join("backups/hybridge-2026-12-24.db");
    std::fs::copy(backup, folder.database()).unwrap();
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).bans, [ban(STEVE)]);
}

// The last step fails here, because a folder has the name of the new backup.
#[test]
fn a_failed_backup_deletes_no_backup_and_leaves_no_partial_file() {
    let folder = Folder::new("daily-backup-fails");
    let store = Store::open(&folder.database()).unwrap();
    store.back_up("2026-12-22", 7).unwrap();
    store.back_up("2026-12-23", 7).unwrap();
    let taken = folder.0.join("backups/hybridge-2026-12-24.db");
    std::fs::create_dir(&taken).unwrap();
    let err = store.back_up("2026-12-24", 1).unwrap_err();
    assert_eq!(err.to_string(), "Is a directory (os error 21)");
    std::fs::remove_dir(&taken).unwrap();
    assert_eq!(
        files(&folder),
        ["hybridge-2026-12-22.db", "hybridge-2026-12-23.db"]
    );
}

#[test]
fn a_failed_backup_marks_its_action_and_the_event() {
    let folder = Folder::new("daily-backup-trace");
    let store = Store::open(&folder.database()).unwrap();
    std::fs::write(folder.0.join("backups"), "").unwrap();
    let (exporter, _guard) = exporting();
    in_an_action(|| assert!(store.back_up("2026-12-24", 7).is_err()));
    let failed = Status::error("another error, whose full text only the logs on stdout hold");
    assert_eq!(
        statuses(&exporter),
        [
            ("prepare_webhook".into(), failed.clone()),
            ("tick".into(), failed)
        ]
    );
}

#[tokio::test]
async fn each_backup_tells_the_core_its_outcome() {
    let folder = Folder::new("daily-backup-outcome");
    let store = Store::open(&folder.database()).unwrap();
    let (priority, mut events) = telemetry::linked();
    let (jobs, _worker) = spawn(store, priority);
    let back_up = || {
        Traced::current(StoreJob::BackUp {
            day: "2026-12-24".into(),
            keep: 7,
        })
    };
    let blocker = folder.0.join("backups");
    std::fs::write(&blocker, "").unwrap();
    jobs.send(back_up()).await.unwrap();
    let (event, _) = events.recv().await.unwrap();
    let Event::BackedUp(Err(err)) = event else {
        panic!("{event:?}");
    };
    assert_eq!(err, "File exists (os error 17)");
    std::fs::remove_file(&blocker).unwrap();
    jobs.send(back_up()).await.unwrap();
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(event, Event::BackedUp(Ok(())));
}
