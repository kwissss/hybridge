use super::*;

fn failing(at: u64) -> Action {
    let facts = [
        ("Error", "database or disk is full"),
        (
            "Effect",
            "Changes stay in memory, and a restart loses them until a write works again.",
        ),
        (
            "What to do",
            "Check the free disk space. Check the permissions of `hybridge.db`.",
        ),
    ];
    bridge_alert(
        AlertKind::DatabaseFailing,
        "Database not saving",
        RED,
        &facts,
        at,
    )
}

fn working(at: u64) -> Action {
    let facts = [(
        "Effect",
        "A change that failed to save is saved the next time it changes. A restart before that loses it.",
    )];
    bridge_alert(
        AlertKind::DatabaseWorks,
        "Database saves again",
        GREEN,
        &facts,
        at,
    )
}

fn failed() -> Event {
    Event::Written(Err("database or disk is full".into()))
}

#[test]
fn failing_writes_alert_once() {
    let (mut core, now) = ready_core();
    assert_eq!(core.handle(failed(), now), [failing(2)]);
    assert_eq!(core.handle(failed(), now), []);
}

#[test]
fn a_write_that_works_again_ends_the_alert() {
    let (mut core, now) = ready_core();
    core.handle(failed(), now);
    assert_eq!(core.handle(Event::Written(Ok(())), now), [working(2)]);
    assert_eq!(core.handle(Event::Written(Ok(())), now), []);
    assert_eq!(core.handle(failed(), now), [failing(2)]);
}

#[test]
fn a_working_write_alone_says_nothing() {
    let (mut core, now) = ready_core();
    assert_eq!(core.handle(Event::Written(Ok(())), now), []);
}
