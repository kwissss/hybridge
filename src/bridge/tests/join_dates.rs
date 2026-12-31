// How long the bridge keeps the join date of a member, which gives the days for automatic ranks.
use super::auto_rank_runs::{logged_in_with, only_alex_has_the_days, read_list};
use super::auto_ranks::{guild, rule};
use super::game_lines::GUILD_MASTER;
use super::members_page::{BRIDGE_ACCOUNT, feed, fetches};
use super::panel::member_press;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

fn list_of_members(names: &str) -> Vec<Event> {
    let online = vec![false; names.matches('●').count()];
    members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Elite --"),
        members_page::listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        members_page::listed(names, &online),
    ])
}

fn both() -> Vec<Event> {
    list_of_members("[MVP+] Alex ●  Bob ●  ")
}

fn only_bob() -> Vec<Event> {
    list_of_members("Bob ●  ")
}

// Alex is 231 days in the guild, which gives Elite. The next run starts a day later.
fn alex_is_listed(lookups: bool) -> (Core, Instant) {
    let (settings, kept) = only_alex_has_the_days(vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ]);
    let kept = Kept {
        last_rank_run: Some(wall(0)),
        ..kept
    };
    let start = (settings.with_lookups(lookups), kept);
    let (core, now, _) = logged_in_with(start, &GUILD_MASTER, both());
    (core, now)
}

pub(super) fn mojang_finds(name: &str, uuid: PlayerUuid) -> Event {
    fetched(
        Fetch::UuidOfName(name.to_ascii_lowercase()),
        &format!(r#"{{"id":"{uuid}","name":"{name}"}}"#),
    )
}

fn leaves(name: &str, uuid: PlayerUuid) -> Vec<Event> {
    let left = line(&format!("{name} left the guild!"));
    vec![left, mojang_finds(name, uuid)]
}

fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now)
}

fn reads_guild(actions: &[Action]) -> bool {
    fetches(actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT))
}

// The members of the last save of the join dates.
fn saved_dates(actions: &[Action]) -> Option<Vec<PlayerUuid>> {
    (actions.iter().rev()).find_map(|action| match action {
        Action::Save(Part::JoinDates(dates)) => Some(dates.iter().map(|date| date.uuid).collect()),
        _ => None,
    })
}

// The bridge does not see the member come back, so the stored join date is of the time before.
#[test]
fn the_days_before_a_leave_do_not_count_for_a_member_who_came_back_unseen() {
    let left = leaves("Alex", ALEX);
    let promoted = Action::SendInGame(format!("g setrank {ALEX} Elite"));
    for (name, lines, list, expected) in [
        ("never left", vec![], both(), vec![promoted]),
        ("a line showed the leave", left, only_bob(), vec![]),
        ("a list showed the leave", vec![], only_bob(), vec![]),
    ] {
        let (mut core, now) = alex_is_listed(true);
        let mut saved = feed(&mut core, lines, now);
        let refresh = now + Duration::from_secs(6 * 3_600);
        let asked = core.handle(Event::Tick, refresh);
        let (_, listed) = read_list(&mut core, asked, refresh, list);
        saved.extend(listed);
        let dates = saved_dates(&saved);
        assert_eq!(dates.is_some(), expected.is_empty(), "{name}");
        assert!(
            dates.is_none_or(|dates| !dates.contains(&ALEX) && dates.contains(&BOB)),
            "{name}"
        );
        let due = now + DAY;
        let started = core.handle(Event::Tick, due);
        let (later, ran) = read_list(&mut core, started, due, both());
        assert_eq!(sends_over_time(&mut core, ran, later), expected, "{name}");
    }
}

// The game lists a renamed member by the old name for a while, which Mojang does not know.
#[test]
fn a_renamed_member_keeps_the_join_date_with_and_without_a_key() {
    for lookups in [true, false] {
        let (mut core, now) = alex_is_listed(lookups);
        let refresh = now + Duration::from_secs(6 * 3_600);
        let asked = core.handle(Event::Tick, refresh);
        let old_name = list_of_members("[MVP+] OldAlex ●  Bob ●  ");
        let (_, mut actions) = read_list(&mut core, asked, refresh, old_name);
        let unknown = Fetch::UuidOfName("oldalex".into());
        actions.extend(core.handle(fetched_with_limit(unknown, 404, "", None), refresh));
        assert_eq!(saved_dates(&actions), None, "{lookups}");
        // Automatic ranks need a key.
        if !lookups {
            continue;
        }
        let due = now + DAY;
        let started = core.handle(Event::Tick, due);
        let mut new_name = both();
        new_name.push(mojang_finds("Alex", ALEX));
        let (later, ran) = read_list(&mut core, started, due, new_name);
        let promoted = Action::SendInGame(format!("g setrank {ALEX} Elite"));
        assert_eq!(sends_over_time(&mut core, ran, later), [promoted]);
    }
}

#[test]
fn a_join_date_from_guild_data_newer_than_the_list_stays_until_a_list_without_the_member() {
    let (mut core, now) = alex_is_listed(true);
    let left = feed(&mut core, leaves("Alex", ALEX), now);
    assert!(!saved_dates(&left).unwrap().contains(&ALEX));
    // Nobody saw Alex come back, and the page reads the guild.
    let later = now + Duration::from_secs(60);
    let opened = open_page(&mut core, later);
    let read = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    assert!(saved_dates(&read).unwrap().contains(&ALEX));
    let left = feed(&mut core, leaves("Bob", BOB), later);
    let dates = saved_dates(&left).unwrap();
    assert!(dates.contains(&ALEX) && !dates.contains(&BOB), "{dates:?}");
    let (_, listed) = read_list(&mut core, opened, later, only_bob());
    assert!(!saved_dates(&listed).unwrap().contains(&ALEX));
}

// The lookup of the old name failed, and Mojang names the player since the list.
#[test]
fn a_renamed_member_keeps_the_join_date_while_the_lookup_of_the_old_name_fails() {
    for lookups in [true, false] {
        let (mut core, now) = alex_is_listed(lookups);
        let refresh = now + Duration::from_secs(15 * 86_400);
        let asked = core.handle(Event::Tick, refresh);
        let old_name = list_of_members("[MVP+] OldAlex ●  Bob ●  ");
        let (later, mut actions) = read_list(&mut core, asked, refresh, old_name);
        let events = [
            fetched_with_limit(Fetch::UuidOfName("oldalex".into()), 500, "", None),
            line("Guild > Alex joined."),
            mojang_finds("Alex", ALEX),
            line("Bob was promoted from Member to Elite"),
            mojang_finds("Bob", BOB),
        ];
        for event in events {
            actions.extend(core.handle(event, later));
        }
        assert_eq!(saved_dates(&actions), None, "{lookups}");
    }
}

// The page read the guild a minute after the start, and Alex left after it.
fn alex_left_after_a_read() -> (Core, Instant) {
    let (mut core, now) = alex_is_listed(true);
    let later = now + Duration::from_secs(60);
    let opened = open_page(&mut core, later);
    assert!(reads_guild(&opened));
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    let (_, listed) = read_list(&mut core, opened, later, both());
    assert!(!reads_guild(&listed), "everybody has a join date");
    feed(&mut core, leaves("Alex", ALEX), later);
    (core, later + Duration::from_secs(600))
}

// The kept answer of the guild is from before the rejoin.
#[test]
fn an_open_page_reads_the_guild_again_when_its_list_shows_a_member_whose_join_was_missed() {
    let (mut core, now) = alex_left_after_a_read();
    let opened = open_page(&mut core, now);
    assert!(!reads_guild(&opened));
    let (later, listed) = read_list(&mut core, opened, now, both());
    assert!(reads_guild(&listed));
    let read = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), later);
    assert!(saved_dates(&read).unwrap().contains(&ALEX));
    let again = later + Duration::from_secs(60);
    let opened = open_page(&mut core, again);
    let (_, listed) = read_list(&mut core, opened, again, both());
    assert!(!reads_guild(&listed));
}

#[test]
fn a_list_that_no_page_asked_for_reads_no_guild_but_the_next_page_does() {
    let (mut core, now) = alex_left_after_a_read();
    // Mojang does not know the name, so only a new list shows who left.
    let mut left = core.handle(line("Steve left the guild!"), now);
    let steve = Fetch::UuidOfName("steve".into());
    left.extend(core.handle(fetched_with_limit(steve, 404, "", None), now));
    let (later, mut after) = read_list(&mut core, left, now, both());
    after.extend(sends_over_time(&mut core, vec![], later));
    assert!(!reads_guild(&after));
    let opened = open_page(&mut core, later + Duration::from_secs(60));
    assert!(reads_guild(&opened));
}

#[test]
fn the_next_page_reads_the_guild_after_a_promotion_shows_a_member_whose_join_was_missed() {
    let (mut core, now) = alex_left_after_a_read();
    let mut promoted = core.handle(line("Alex was promoted from Member to Elite"), now);
    promoted.extend(core.handle(mojang_finds("Alex", ALEX), now));
    assert!(!reads_guild(&promoted));
    assert!(reads_guild(&open_page(&mut core, now)));
}

#[test]
fn the_next_page_reads_the_guild_after_mojang_names_a_listed_player_without_a_join_date() {
    let (mut core, now) = alex_left_after_a_read();
    let opened = open_page(&mut core, now);
    assert!(!reads_guild(&opened));
    let with_dave = list_of_members("[MVP+] Dave ●  Bob ●  ");
    let (later, listed) = read_list(&mut core, opened, now, with_dave);
    let dave = PlayerUuid::parse("da7e0000da7e0000da7e0000da7e0000").unwrap();
    let named = core.handle(mojang_finds("Dave", dave), later);
    assert!(!reads_guild(&listed) && !reads_guild(&named));
    assert!(reads_guild(&open_page(&mut core, later)));
}
