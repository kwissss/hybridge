use super::*;

const FAILED: &str = "Today's backup of the database failed. Check the free disk space and the \
                      permissions of the backups folder beside hybridge.db. The next try is \
                      tomorrow, or after a restart. The error is `database or disk is full`.";

const WORKS: &str = "Backups of the database work again.";

// Midnight UTC after the wall clock of settings(), which is 2023-11-14 at 22:13:20.
const TO_MIDNIGHT: Duration = Duration::from_secs(6_400);

const DAY: Duration = Duration::from_secs(86_400);

fn failed() -> Event {
    Event::BackedUp(Err("database or disk is full".into()))
}

fn core_with(keep: u32, last_backup: Option<&str>) -> Core {
    let kept = Kept {
        last_backup: last_backup.map(Into::into),
        ..Kept::default()
    };
    core_from((settings().with_backups(keep), kept))
}

// The day and the count of each backup that the event starts.
fn started(core: &mut Core, event: Event, now: Instant) -> Vec<(String, u32)> {
    (core.handle(event, now).into_iter())
        .filter_map(|action| match action {
            Action::BackUp { day, keep } => Some((day, keep)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_running_bridge_writes_one_backup_a_day() {
    let mut core = core_with(7, None);
    let start = Instant::now();
    let midnight = start + TO_MIDNIGHT;
    let second = Duration::from_secs(1);
    for (at, day) in [
        (start, Some("2023-11-14")),
        (start + second, None),
        (midnight - second, None),
        (midnight, Some("2023-11-15")),
        (midnight + second, None),
        (midnight + DAY - second, None),
        (midnight + DAY, Some("2023-11-16")),
    ] {
        let expected: Vec<(String, u32)> = day.map(|day| (day.into(), 7)).into_iter().collect();
        let after = at - start;
        assert_eq!(started(&mut core, Event::Tick, at), expected, "{after:?}");
    }
}

#[test]
fn a_restart_writes_no_second_backup_on_the_same_day() {
    let start = Instant::now();
    for (last, expected) in [
        ("2023-11-14", vec![]),
        ("2023-11-13", vec![("2023-11-14".into(), 3)]),
        // The clock of the host was ahead during an earlier run.
        ("2031-01-01", vec![("2023-11-14".into(), 3)]),
    ] {
        let mut core = core_with(3, Some(last));
        assert_eq!(started(&mut core, Event::Tick, start), expected, "{last}");
        let midnight = start + TO_MIDNIGHT;
        assert_eq!(
            started(&mut core, Event::Tick, midnight),
            [("2023-11-15".into(), 3)],
            "{last}"
        );
    }
}

#[test]
fn a_count_of_0_turns_backups_off() {
    let mut core = core_with(0, None);
    let start = Instant::now();
    for days in 0..3 {
        assert_eq!(started(&mut core, Event::Tick, start + DAY * days), []);
    }
}

#[test]
fn a_stop_starts_no_backup() {
    let mut core = core_with(7, None);
    let start = Instant::now();
    assert_eq!(started(&mut core, Event::Tick, start).len(), 1);
    let stop = Event::ShuttingDown(StopReason::Sigterm);
    assert_eq!(started(&mut core, stop, start + TO_MIDNIGHT), []);
}

#[test]
fn failing_backups_alert_once_until_one_works() {
    let (mut core, now) = ready_core_with(settings().with_backups(7));
    assert_eq!(
        core.handle(failed(), now),
        [alert(AlertKind::BackupFailed, FAILED, RED)]
    );
    assert_eq!(started(&mut core, Event::Tick, now), []);
    let tomorrow = now + DAY;
    assert_eq!(started(&mut core, Event::Tick, tomorrow).len(), 1);
    assert_eq!(core.handle(failed(), tomorrow), []);
    assert_eq!(
        core.handle(Event::BackedUp(Ok(())), tomorrow),
        [alert(AlertKind::BackupWorks, WORKS, GREEN)]
    );
    assert_eq!(core.handle(Event::BackedUp(Ok(())), tomorrow), []);
}
