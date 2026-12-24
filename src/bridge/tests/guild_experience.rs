use super::auto_rank_runs::logged_in;
use super::member_card::picks;
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, fetches, officer_opens};
use super::player_directory::guild_with;
use super::restarts::Folder;
use super::*;
use crate::bridge::guild_api::Day;
use crate::store::Store;
use std::path::Path;

const DAY: Duration = Duration::from_secs(86_400);

fn guild_read(actions: &[Action]) -> bool {
    fetches(actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT))
}

// logged_in ends 4 seconds after the wall clock of the settings, so this gives the moment of
// wall(seconds).
fn at(later: Instant, seconds: u64) -> Instant {
    later - Duration::from_secs(4) + Duration::from_secs(seconds)
}

pub(crate) fn day(uuid: PlayerUuid, day: &str, experience: u64) -> ExperienceDay {
    ExperienceDay {
        uuid,
        day: Day::parse(day).unwrap(),
        experience,
    }
}

// No Store method reads the guild experience back, so a test reads its table.
pub(crate) fn saved_days(database: &Path) -> Vec<ExperienceDay> {
    let connection = rusqlite::Connection::open(database).unwrap();
    let mut rows = connection
        .prepare("SELECT uuid, day, experience FROM guild_experience ORDER BY uuid, day")
        .unwrap();
    rows.query_map([], |row| {
        let uuid: String = row.get(0)?;
        let date: String = row.get(1)?;
        let experience: i64 = row.get(2)?;
        let uuid = PlayerUuid::parse(&uuid).unwrap();
        Ok(day(uuid, &date, experience.try_into().unwrap()))
    })
    .unwrap()
    .collect::<rusqlite::Result<_>>()
    .unwrap()
}

// The days of HYPIXEL_GUILD in the order of the save, with Steve's experience of 2026-12-17.
fn fixture_days(steve_today: u64) -> Vec<ExperienceDay> {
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
        day(STEVE, "2026-12-17", steve_today),
    ]);
    days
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

// A member card's read counts as the day's read.
#[test]
fn a_read_for_a_member_card_holds_back_the_daily_read() {
    let kept = Kept {
        last_guild_data_read: Some(wall(10)),
        ..Kept::default()
    };
    let (mut core, later, _) = logged_in((settings(), kept));
    officer_opens(&mut core, at(later, 20));
    let opened = picks(&mut core, STEVE.as_str(), at(later, 20));
    assert!(guild_read(&opened), "{opened:?}");
    assert!(
        opened.contains(&Action::Save(Part::LastGuildDataRead(Some(wall(20))))),
        "{opened:?}"
    );
    let ticked = core.handle(Event::Tick, at(later, 11) + DAY);
    assert!(!guild_read(&ticked), "{ticked:?}");
}

// Steve's experience of 2026-12-17 grew between the reads, and the later read overwrites it.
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
        read.contains(&Action::Save(Part::GuildExperience(vec![day(
            STEVE,
            "2026-12-17",
            12_345
        )]))),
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
    assert_eq!(saved_days(&database), fixture_days(12_345));

    let (mut core, later, started) = logged_in((settings(), kept));
    assert!(!guild_read(&started), "{started:?}");
    let early = core.handle(Event::Tick, at(later, 3) + 2 * DAY);
    assert!(!guild_read(&early), "{early:?}");
    let due = core.handle(Event::Tick, at(later, 4) + 2 * DAY);
    assert!(guild_read(&due), "{due:?}");
}

// The core keeps no days, so a read saves every member's days, also those that did not change.
#[test]
fn every_read_of_the_guild_data_saves_each_members_days() {
    let (mut core, later, started) = logged_in((settings(), Kept::default()));
    assert!(guild_read(&started), "{started:?}");
    let first = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    let next = core.handle(Event::Tick, at(later, 3) + DAY);
    assert!(guild_read(&next), "{next:?}");
    let again = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD),
        at(later, 4) + DAY,
    );
    for read in [first, again] {
        assert!(
            read.contains(&Action::Save(Part::GuildExperience(fixture_days(10_000)))),
            "{read:?}"
        );
    }
}

// The store compares days as text, which holds only for Hypixel's form 2026-12-17.
#[test]
fn a_day_of_another_form_is_not_saved() {
    let (mut core, later, started) = logged_in((settings(), Kept::default()));
    assert!(guild_read(&started), "{started:?}");
    let guild = format!(
        r#"{{"success":true,"guild":{{"members":[{{"uuid":"{STEVE}","joined":1680000000000,"expHistory":{{"2026-12-17":5,"2026-12-1x":6,"17-12-2026":7,"2026-12-170":8,"":9}}}}]}}}}"#
    );
    let read = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    assert!(
        read.contains(&Action::Save(Part::GuildExperience(vec![day(
            STEVE,
            "2026-12-17",
            5
        )]))),
        "{read:?}"
    );
}

// A member card that opens within the hour of the cached answer reads nothing from the API, so the day
// counts from the read that went out.
#[test]
fn a_cached_answer_for_a_member_card_does_not_move_the_last_read() {
    let kept = Kept {
        last_guild_data_read: Some(wall(10)),
        ..Kept::default()
    };
    let (mut core, later, _) = logged_in((settings(), kept));
    officer_opens(&mut core, at(later, 20));
    let opened = picks(&mut core, STEVE.as_str(), at(later, 20));
    assert!(guild_read(&opened), "{opened:?}");
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD),
        at(later, 20),
    );
    officer_opens(&mut core, at(later, 30));
    let again = picks(&mut core, STEVE.as_str(), at(later, 30));
    assert!(!guild_read(&again), "{again:?}");
    assert!(
        !again
            .iter()
            .any(|action| matches!(action, Action::Save(Part::LastGuildDataRead(_)))),
        "{again:?}"
    );
    let ticked = core.handle(Event::Tick, at(later, 21) + DAY);
    assert!(guild_read(&ticked), "{ticked:?}");
}
