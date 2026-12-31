use std::time::{Duration, Instant};

use rusqlite::Connection;
use tokio::sync::mpsc::error::TrySendError;

use super::tests::{FOREVER, answer, at, commissions, file, open, rows, total, write};
use super::*;
use crate::bridge::tests::gains::{question, stoneworms};
use crate::bridge::tests::{POLARBLUNK, STEVE};
use crate::bridge::{Event, Fetch, PlayerHistoryNews};
use crate::sqlite::free_space;
use crate::store::tests::Folder;
use crate::telemetry::{Traced, linked};

const NOT_SET: Setting<PlayerHistoryKeep> = Setting {
    value: PlayerHistoryKeep::Days(7),
    source: Source::Default,
};

const ENOUGH: Duration = Duration::from_secs(60);

fn read(count: u64) -> Traced<Job> {
    Traced::current(Job::Keep(commissions(STEVE, count, at(0))))
}

#[tokio::test]
async fn a_file_that_cannot_be_used_turns_the_history_off_with_one_notice() {
    type Case = (&'static str, fn(&Folder), &'static str);
    let cases: [Case; 3] = [
        (
            "damaged",
            |folder| std::fs::write(file(folder), "no database at all").unwrap(),
            "player-history.db is damaged. SQLite says `file is not a database`. Move it away and \
             restart, and Hybridge makes a new one",
        ),
        (
            "newer",
            |folder| {
                drop(open(folder));
                let connection = Connection::open(file(folder)).unwrap();
                connection.execute_batch("PRAGMA user_version = 2").unwrap();
            },
            "player-history.db has schema version 2, but this Hybridge knows only up to 1, so \
             start the newer Hybridge that wrote it",
        ),
        (
            "not to open",
            |folder| std::fs::create_dir(file(folder)).unwrap(),
            "cannot open player-history.db. The system says `Is a directory (os error 21)`. Check \
             the permissions of the file, then restart",
        ),
    ];
    for (label, make, text) in cases {
        let folder = Folder::new("history-worker-off");
        make(&folder);
        let (priority, mut events) = linked();
        let (entries, worker) = spawn(file(&folder), NOT_SET, free_space, priority);
        assert!(worker.finish(ENOUGH).await);
        let (event, _) = events.recv().await.unwrap();
        let off = PlayerHistoryNews::Off(text.into());
        assert_eq!(event, Event::PlayerHistory(off), "{label}");
        // The core goes on, and each entry finds the queue closed.
        assert!(matches!(
            entries.try_send(read(1)),
            Err(TrySendError::Closed(_))
        ));
        assert!(events.recv().await.is_none(), "{label}");
    }
}

#[tokio::test]
async fn the_core_learns_of_each_failed_write_and_of_the_first_that_works_again() {
    let folder = Folder::new("history-worker-writes");
    let (priority, mut events) = linked();
    let (entries, worker) = spawn(file(&folder), FOREVER, free_space, priority);
    // SQLite stores no NaN.
    let refused = || {
        let networth = PlayerHistoryEntry::Networth(total(f64::NAN, at(0)));
        Traced::current(Job::Keep(networth))
    };
    let without_data = r#"{"success":true,"player":null}"#;
    let without_data = answer(Fetch::Player(STEVE), without_data, at(0));
    entries.send(read(1)).await.unwrap();
    entries.send(refused()).await.unwrap();
    entries.send(refused()).await.unwrap();
    // It is no write, so it does not say that the writes work again.
    entries
        .send(Traced::current(Job::Keep(without_data)))
        .await
        .unwrap();
    entries.send(refused()).await.unwrap();
    entries.send(read(2)).await.unwrap();
    entries.send(read(3)).await.unwrap();
    // The worker writes what waits, and then ends.
    drop(entries);
    assert!(worker.finish(ENOUGH).await);
    let mut news = Vec::new();
    while let Some((event, _)) = events.recv().await {
        news.push(event);
    }
    let written = |result| Event::PlayerHistory(PlayerHistoryNews::Written(result));
    let failed = || written(Err("NOT NULL constraint failed: networths.total".into()));
    assert_eq!(news, [failed(), failed(), failed(), written(Ok(()))]);
    assert_eq!(rows(&folder).len(), 3);
}

#[tokio::test]
async fn a_question_reads_what_the_worker_wrote_before_it_and_a_failed_read_says_so() {
    let folder = Folder::new("history-worker-reads");
    let (priority, mut events) = linked();
    let (jobs, _worker) = spawn(file(&folder), FOREVER, free_space, priority);
    let profiles = Fetch::Profiles(POLARBLUNK);
    let day_after = question().since + Duration::from_secs(86_400);
    let entry = answer(profiles, &stoneworms(411), day_after);
    let read = |earlier| Event::PlayerHistoryRead {
        question: question().id,
        earlier,
    };
    jobs.send(Traced::current(Job::Keep(entry))).await.unwrap();
    let ask = || Traced::current(Job::Read(question()));
    jobs.send(ask()).await.unwrap();
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(event, read(Some(vec![Some(411), Some(0)])));
    let connection = Connection::open(file(&folder)).unwrap();
    // A damaged record is no failure while another one has the numbers.
    let damaged = "INSERT INTO player_reads (kind, player, profile, first_at, last_at, data)
                   SELECT kind, player, profile, first_at - 60, last_at - 60, x'00'
                   FROM player_reads";
    connection.execute_batch(damaged).unwrap();
    jobs.send(ask()).await.unwrap();
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(event, read(Some(vec![Some(411), Some(0)])));
    // The answer went out without gains, so the worker has other jobs to do.
    let mut nobody_waits = question();
    nobody_waits.until = Instant::now();
    jobs.send(Traced::current(Job::Read(nobody_waits)))
        .await
        .unwrap();
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(event, read(Some(vec![None, None])));
    let without_table = "ALTER TABLE player_reads RENAME TO moved";
    connection.execute_batch(without_table).unwrap();
    jobs.send(ask()).await.unwrap();
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(event, read(None));
}

#[tokio::test]
async fn a_long_history_without_the_variable_gives_one_notice_at_the_start() {
    let folder = Folder::new("history-worker-long");
    let mut history = open(&folder);
    let last = 31 * 86_400;
    write(&mut history, commissions(STEVE, 1, at(0)), at(0));
    write(&mut history, commissions(STEVE, 2, at(last)), at(last));
    drop(history);
    let (priority, mut events) = linked();
    let (entries, worker) = spawn(file(&folder), NOT_SET, free_space, priority);
    entries.send(read(3)).await.unwrap();
    drop(entries);
    assert!(worker.finish(ENOUGH).await);
    let (event, _) = events.recv().await.unwrap();
    assert_eq!(
        event,
        Event::PlayerHistory(PlayerHistoryNews::NothingDeleted)
    );
    assert!(events.recv().await.is_none());
    assert_eq!(rows(&folder).len(), 3);
}

#[tokio::test]
async fn a_nearly_full_volume_gives_one_notice_and_a_refused_record_is_no_write_that_works() {
    let folder = Folder::new("history-worker-room");
    let (priority, mut events) = linked();
    let (entries, worker) = spawn(file(&folder), FOREVER, |_| Ok(0), priority);
    // SQLite stores no NaN.
    let failing = PlayerHistoryEntry::Networth(total(f64::NAN, at(0)));
    entries
        .send(Traced::current(Job::Keep(failing)))
        .await
        .unwrap();
    entries.send(read(1)).await.unwrap();
    entries.send(read(2)).await.unwrap();
    drop(entries);
    assert!(worker.finish(ENOUGH).await);
    let mut news = Vec::new();
    while let Some((event, _)) = events.recv().await {
        news.push(event);
    }
    let failed = Err("NOT NULL constraint failed: networths.total".into());
    assert_eq!(
        news,
        [
            Event::PlayerHistory(PlayerHistoryNews::Written(failed)),
            Event::PlayerHistory(PlayerHistoryNews::NothingStored),
        ]
    );
    assert!(rows(&folder).is_empty());
}

// A core that hangs keeps its end of the queue.
#[tokio::test]
async fn an_idle_worker_ends_after_the_time_of_the_stop_while_the_queue_is_open() {
    let folder = Folder::new("history-worker-idle");
    let (priority, _events) = linked();
    let (entries, worker) = spawn(file(&folder), FOREVER, free_space, priority);
    entries.send(read(1)).await.unwrap();
    let finished = worker.finish(Duration::from_millis(100));
    let finished = tokio::time::timeout(Duration::from_secs(2), finished).await;
    assert_eq!(finished, Ok(false));
    assert!(entries.is_closed());
}

// Statements that never end stand for the deletes and the vacuum of a large file.
#[tokio::test]
async fn a_statement_that_still_runs_after_the_time_of_the_stop_ends_without_a_notice() {
    let old = 9 * 86_400;
    for (label, statement) in [("at the start", "DELETE"), ("of a write", "INSERT")] {
        let folder = Folder::new("history-worker-stop");
        let mut history = open(&folder);
        write(&mut history, commissions(STEVE, 1, at(0)), at(0));
        write(&mut history, commissions(STEVE, 2, at(old)), at(old));
        drop(history);
        let before = rows(&folder);
        let endless = format!(
            "CREATE VIEW endless AS WITH RECURSIVE number(n) AS (
                 SELECT 1 UNION ALL SELECT n + 1 FROM number
             ) SELECT n FROM number;
             CREATE TRIGGER slow AFTER {statement} ON player_reads BEGIN
                 SELECT max(n) FROM endless;
             END;"
        );
        let connection = Connection::open(file(&folder)).unwrap();
        connection.execute_batch(&endless).unwrap();
        drop(connection);
        let keep = match statement {
            "DELETE" => NOT_SET,
            _ => FOREVER,
        };
        let (priority, mut events) = linked();
        let (entries, worker) = spawn(file(&folder), keep, free_space, priority);
        entries.send(read(3)).await.unwrap();
        entries.send(read(4)).await.unwrap();
        // SQLite makes the journal for the first change of a transaction.
        let journal = folder.0.join("player-history.db-journal");
        while !journal.exists() {
            tokio::task::yield_now().await;
        }
        assert!(!worker.finish(Duration::ZERO).await, "{label}");
        assert_eq!(rows(&folder), before, "{label}");
        assert!(events.recv().await.is_none(), "{label}");
    }
}
