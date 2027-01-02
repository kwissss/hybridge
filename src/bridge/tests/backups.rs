use super::stop_alerts::alerts;
use super::*;

fn failed_alert(at: u64) -> Action {
    let facts = [
        ("Error", "database or disk is full"),
        (
            "What to do",
            "Check the free disk space. Check the permissions of the backups folder.",
        ),
    ];
    bridge_alert(
        AlertKind::BackupFailed,
        "Database backup failed",
        RED,
        &facts,
        at,
    )
}

fn works_alert(first_failure: u64, at: u64) -> Action {
    let first = format!("<t:{}:f>", 1_700_000_000 + first_failure);
    let facts = [("First failure", first.as_str())];
    let header = "Database backups work again";
    bridge_alert(AlertKind::BackupWorks, header, GREEN, &facts, at)
}

// Midnight UTC after the wall clock of settings(), which is 2023-11-14 at 22:13:20.
const TO_MIDNIGHT: Duration = Duration::from_secs(6_400);

const DAY: Duration = Duration::from_secs(86_400);

fn failed() -> Event {
    Event::BackedUp(Err("database or disk is full".into()))
}

fn core_with(keep: u32) -> Core {
    core_from(settings().with_backups(keep))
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
    let mut core = core_with(7);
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
fn a_count_of_0_turns_backups_off() {
    let mut core = core_with(0);
    let start = Instant::now();
    for days in 0..3 {
        assert_eq!(started(&mut core, Event::Tick, start + DAY * days), []);
    }
}

#[test]
fn a_stop_starts_no_backup() {
    let mut core = core_with(7);
    let start = Instant::now();
    assert_eq!(started(&mut core, Event::Tick, start).len(), 1);
    let stop = Event::ShuttingDown(StopReason::Sigterm);
    assert_eq!(started(&mut core, stop, start + TO_MIDNIGHT), []);
}

#[test]
fn failing_backups_alert_once_until_one_works() {
    let (mut core, now) = ready_core_with(settings().with_backups(7));
    assert_eq!(core.handle(failed(), now), [failed_alert(2)]);
    assert_eq!(started(&mut core, Event::Tick, now), []);
    let tomorrow = now + DAY;
    assert_eq!(started(&mut core, Event::Tick, tomorrow).len(), 1);
    assert_eq!(core.handle(failed(), tomorrow), []);
    assert_eq!(
        core.handle(Event::BackedUp(Ok(())), tomorrow),
        [works_alert(2, 2 + 86_400)]
    );
    assert_eq!(core.handle(Event::BackedUp(Ok(())), tomorrow), []);
}

#[test]
fn the_end_of_failed_backups_names_the_first_failure_also_after_several_days() {
    let (mut core, now) = ready_core_with(settings().with_backups(7));
    core.handle(failed(), now);
    for day in 1..=3 {
        assert_eq!(alerts(core.handle(failed(), now + DAY * day)), []);
    }
    assert_eq!(
        alerts(core.handle(Event::BackedUp(Ok(())), now + DAY * 4)),
        [works_alert(2, 2 + 4 * 86_400)]
    );
    // The next failure starts again.
    let later = now + DAY * 5;
    assert_eq!(
        alerts(core.handle(failed(), later)),
        [failed_alert(2 + 5 * 86_400)]
    );
    assert_eq!(
        alerts(core.handle(Event::BackedUp(Ok(())), later)),
        [works_alert(2 + 5 * 86_400, 2 + 5 * 86_400)]
    );
}
