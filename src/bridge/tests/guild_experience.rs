use super::auto_rank_runs::logged_in;
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, fetches, officer_opens};
use super::player_directory::guild_with;
use super::restarts::Folder;
use super::*;
use crate::store::Store;

const DAY: Duration = Duration::from_secs(86_400);

fn guild_read(actions: &[Action]) -> bool {
    fetches(actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT))
}

// logged_in ends 4 seconds after the wall clock of the settings, so this gives the moment of
// wall(seconds).
fn at(later: Instant, seconds: u64) -> Instant {
    later - Duration::from_secs(4) + Duration::from_secs(seconds)
}

fn day(uuid: PlayerUuid, day: &str, experience: u64) -> ExperienceDay {
    ExperienceDay {
        uuid,
        day: day.into(),
        experience,
    }
}

#[test]
fn the_guild_data_is_read_a_day_after_the_last_read_without_a_page_or_automatic_ranks() {
    let kept = Kept {
        last_guild_data_read: Some(wall(10)),
        ..Kept::default()
    };
    let (mut core, later, started) = logged_in((settings(), kept));
    assert!(!guild_read(&started), "{started:?}");
    let early = core.handle(Event::Tick, at(later, 10) + DAY);
    assert!(!guild_read(&early), "{early:?}");
    let due = core.handle(Event::Tick, at(later, 11) + DAY);
    assert_eq!(fetches(&due), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    assert!(
        due.contains(&Action::Save(Part::LastGuildDataRead(Some(wall(11) + DAY)))),
        "{due:?}"
    );
    let next = core.handle(Event::Tick, at(later, 12) + DAY);
    assert!(!guild_read(&next), "{next:?}");
}

#[test]
fn without_a_key_the_guild_data_is_never_read() {
    let (mut core, later, started) = logged_in((settings().with_lookups(false), Kept::default()));
    let mut actions = started;
    actions.extend(core.handle(Event::Tick, later + 2 * DAY));
    assert!(!guild_read(&actions), "{actions:?}");
}

// A page's read counts as the day's read.
#[test]
fn a_read_for_the_members_page_holds_back_the_daily_read() {
    let kept = Kept {
        last_guild_data_read: Some(wall(10)),
        ..Kept::default()
    };
    let (mut core, later, _) = logged_in((settings(), kept));
    let opened = officer_opens(&mut core, at(later, 20));
    assert!(guild_read(&opened), "{opened:?}");
    assert!(
        opened.contains(&Action::Save(Part::LastGuildDataRead(Some(wall(20))))),
        "{opened:?}"
    );
    let ticked = core.handle(Event::Tick, at(later, 11) + DAY);
    assert!(!guild_read(&ticked), "{ticked:?}");
}

// Steve's experience of 2026-12-17 grew between the reads, and the later read lists only that
// day.
#[test]
fn the_guild_experience_of_each_day_and_the_time_of_the_last_read_survive_a_restart() {
    let folder = Folder::new("guild-experience");
    let database = folder.0.join("hybridge.db");
    let (mut core, later, mut actions) = logged_in((settings(), Kept::default()));
    assert!(guild_read(&actions), "{actions:?}");
    actions.extend(core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later));
    let next = core.handle(Event::Tick, at(later, 3) + DAY);
    assert!(guild_read(&next), "{next:?}");
    actions.extend(next);
    let grown = guild_with(&[(STEVE, 12_345)]);
    let read = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), &grown),
        at(later, 4) + DAY,
    );
    assert!(
        read.contains(&Action::Save(Part::GuildExperience(RowChanges {
            written: vec![day(STEVE, "2026-12-17", 12_345)],
            removed: vec![],
        }))),
        "{read:?}"
    );
    actions.extend(read);
    let store = Store::open(&database).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(4) + DAY).unwrap();
        }
    }
    drop(store);

    let store = Store::open(&database).unwrap();
    let kept = store.kept(wall(5) + DAY).unwrap();
    assert_eq!(kept.last_guild_data_read, Some(wall(3) + DAY));
    let mut days: Vec<ExperienceDay> = [
        "2026-12-11",
        "2026-12-12",
        "2026-12-13",
        "2026-12-14",
        "2026-12-15",
        "2026-12-16",
        "2026-12-17",
    ]
    .into_iter()
    .map(|date| day(BRIDGE_ACCOUNT, date, 0))
    .collect();
    days.extend([
        day(STEVE, "2026-12-11", 0),
        day(STEVE, "2026-12-12", 0),
        day(STEVE, "2026-12-13", 5),
        day(STEVE, "2026-12-14", 40),
        day(STEVE, "2026-12-15", 300),
        day(STEVE, "2026-12-16", 2_000),
        day(STEVE, "2026-12-17", 12_345),
    ]);
    assert_eq!(kept.guild_experience, days);

    let (mut core, later, started) = logged_in((settings(), kept));
    assert!(!guild_read(&started), "{started:?}");
    let early = core.handle(Event::Tick, at(later, 3) + 2 * DAY);
    assert!(!guild_read(&early), "{early:?}");
    let due = core.handle(Event::Tick, at(later, 4) + 2 * DAY);
    assert!(guild_read(&due), "{due:?}");
}
