use super::*;

const FAILING: &str = "Cannot write to the database, so changes stay in memory and a restart \
                       loses them until a write works again. Check the free disk space and the \
                       permissions of hybridge.db. SQLite says `database or disk is full`.";

const WORKING: &str = "Writing to the database works again. A change that failed to save is \
                       saved the next time it changes, and a restart before that loses it.";

fn failed() -> Event {
    Event::Written(Err("database or disk is full".into()))
}

#[test]
fn failing_writes_alert_once() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(failed(), now),
        [alert(AlertKind::DatabaseFailing, FAILING, RED)]
    );
    assert_eq!(core.handle(failed(), now), []);
}

#[test]
fn a_write_that_works_again_ends_the_alert() {
    let (mut core, now) = ready_core();
    core.handle(failed(), now);
    assert_eq!(
        core.handle(Event::Written(Ok(())), now),
        [alert(AlertKind::DatabaseWorks, WORKING, GREEN)]
    );
    assert_eq!(core.handle(Event::Written(Ok(())), now), []);
    assert_eq!(
        core.handle(failed(), now),
        [alert(AlertKind::DatabaseFailing, FAILING, RED)]
    );
}

#[test]
fn a_working_write_alone_says_nothing() {
    let (mut core, now) = ready_core();
    assert_eq!(core.handle(Event::Written(Ok(())), now), []);
}
