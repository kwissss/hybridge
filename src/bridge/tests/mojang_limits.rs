// What a person hears while Mojang limits the requests of the bridge, and what waits until the
// limit ends.
use super::accounts::{forcelink, link_slash, unlink_slash};
use super::bans::{ban, core_with_ban, steve};
use super::chat_authors::command_line;
use super::escaped_officer_names::admin_slash;
use super::guild_by_name::{LED_BY_NOBODY, asks, led_by, names_bob, stone_masons};
use super::guild_keys::steve_in_the_guild;
use super::join_requests::JOINED;
use super::lookups::{answers, prefix_from, uuid};
use super::members_page::fetches;
use super::mentioned_names::{linked, prefix};
use super::moderation::officer_slash;
use super::player_directory::unknown_members_listed_with;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);
const LIMITED: &str = "Mojang limits the bridge right now. Try again in 4m.";

pub(super) fn limit(fetch: Fetch, seconds: u64) -> Event {
    Event::Fetched(Fetched {
        fetch,
        result: Ok(ApiResponse {
            status: 429,
            body: String::new(),
            rate_limit: None,
            retry_after: Some(Duration::from_secs(seconds)),
        }),
    })
}

fn level(user: u64, name: &str) -> Event {
    prefix_from(user, &format!("!level {name}"))
}

#[test]
fn a_mojang_limit_answers_the_people_behind_each_name_at_once_and_nobody_later() {
    let (mut core, now) = settled_core();
    let reset = now + Duration::from_secs(240);
    core.handle(level(1, "Steve"), now);
    core.handle(level(2, "Alex"), now);
    let paused = core.handle(limit(uuid("steve"), 240), now);
    assert_eq!(answers(&mut core, paused, now), [gc(LIMITED)]);
    let later = now + Duration::from_secs(60);
    let paused = core.handle(limit(uuid("alex"), 180), later);
    let three_minutes = LIMITED.replace("4m", "3m");
    assert_eq!(answers(&mut core, paused, later), [gc(&three_minutes)]);
    let later = now + Duration::from_secs(120);
    let asked = core.handle(level(3, "PolarBlunk"), later);
    assert_eq!(fetches(&asked), Vec::<&Fetch>::new());
    let two_minutes = LIMITED.replace("4m", "2m");
    assert_eq!(answers(&mut core, asked, later), [gc(&two_minutes)]);

    let after = core.handle(Event::Tick, reset);
    assert_eq!(fetches(&after), Vec::<&Fetch>::new());
    let asked = core.handle(level(4, "Steve"), reset);
    assert_eq!(fetches(&asked), [&uuid("steve")]);
}

#[test]
fn a_wait_past_the_end_of_the_clock_counts_as_a_minute() {
    let (mut core, now) = settled_core();
    core.handle(level(1, "Steve"), now);
    let paused = core.handle(limit(uuid("steve"), u64::MAX), now);
    let text = "Mojang limits the bridge right now. Try again in 1m.";
    assert_eq!(answers(&mut core, paused, now), [gc(text)]);
}

// Each command that asks Mojang about Steve.
fn asks_about_steve() -> Vec<(&'static str, Event)> {
    let id = STEVE.as_str();
    vec![
        ("a name", officer_slash("invite", &["Steve"], "t1")),
        ("a ban", officer_slash("ban", &["Steve", "spam"], "t1")),
        ("an unban", officer_slash("unban", &["Steve"], "t1")),
        ("a mention", officer_slash("invite", &["<@9>"], "t1")),
        ("a boop", prefix("!boop <@9>", &[], &[])),
        ("a UUID", officer_slash("invite", &[id], "t1")),
        ("a ban of a UUID", officer_slash("ban", &[id, "spam"], "t1")),
        ("an unban of a UUID", officer_slash("unban", &[id], "t1")),
        ("a kick of a UUID", admin_slash("kick", &[id, "spam"], "t1")),
        ("a forced link", forcelink(3, &[ADMIN_ROLE], "7", "Steve")),
        ("a link", link_slash(7, "t1", &["Steve"])),
        ("an unlink", unlink_slash(3, "Steve", &[ADMIN_ROLE])),
        (
            "an inactivity notice",
            officer_slash("inactivity", &["2 weeks", "exams", "Steve"], "t1"),
        ),
        ("a line in the game", command_line("!help")),
    ]
}

#[test]
fn a_command_during_a_mojang_limit_does_nothing_but_name_the_limit() {
    for (label, event) in asks_about_steve() {
        // The name of a mentioned player is 15 days old, and nobody knows the others.
        let kept = match label {
            "a mention" | "a boop" => linked(15 * DAY),
            _ => Kept {
                bans: vec![ban("spam", None)],
                ..Kept::default()
            },
        };
        let (mut core, now) = settled_core_with(kept);
        let mut actions = core.handle(event, now);
        let asked: Vec<Fetch> = fetches(&actions).into_iter().cloned().collect();
        let [fetch] = asked.as_slice() else {
            panic!("{label}: {actions:?}");
        };
        actions.extend(core.handle(limit(fetch.clone(), 240), now));
        let kept = |action: &Action| matches!(action, Action::Save(Part::Bans(_) | Part::Links(_)));
        assert!(!actions.iter().any(kept), "{label}: {actions:?}");
        let shown = format!("{actions:?}");
        let lines = answers(&mut core, actions, now);
        assert!(
            lines.iter().all(|line| *line == gc(LIMITED)),
            "{label}: {lines:?}"
        );
        let answered = shown.contains(LIMITED) || !lines.is_empty();
        assert!(answered, "{label}: {shown}");
        let reset = now + Duration::from_secs(240);
        let mut after = core.handle(Event::Tick, reset);
        after.extend(core.handle(steve(), reset));
        assert_eq!(answers(&mut core, after, reset), [], "{label}");
    }
}

// Otherwise the bridge would welcome a banned player.
#[test]
fn a_join_that_waits_for_the_name_that_a_person_asked_for_is_checked_after_the_limit() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    let reset = now + Duration::from_secs(240);
    core.handle(line(JOINED), now);
    core.handle(officer_slash("unban", &["Steve"], "t1"), now);
    let paused = core.handle(limit(uuid("steve"), 240), now);
    assert!(format!("{paused:?}").contains(LIMITED), "{paused:?}");
    assert_eq!(answers(&mut core, paused, now), []);

    let after = core.handle(Event::Tick, reset);
    assert_eq!(fetches(&after), [&uuid("steve")]);
    let checked = core.handle(steve(), reset);
    let kick = Action::SendInGame(format!("g kick {STEVE} griefing"));
    assert!(checked.contains(&kick), "{checked:?}");
    assert!(!format!("{checked:?}").contains("Unban"), "{checked:?}");
}

#[test]
fn a_name_in_a_batch_of_the_member_list_gets_the_failure_and_the_batch_goes_after_the_limit() {
    let (mut core, now, batches) = unknown_members_listed_with(settings());
    let reset = now + Duration::from_secs(240);
    core.handle(limit(batches[0].clone(), 240), now);
    let asked = core.handle(level(1, "Member000"), now);
    assert!(answers(&mut core, asked, now).contains(&gc(LIMITED)));
    let after = core.handle(Event::Tick, reset);
    assert!(fetches(&after).contains(&&batches[0]), "{after:?}");
}

// The name was in no batch yet, so the question took it out of the background.
#[test]
fn a_name_that_a_person_asked_for_goes_back_to_the_member_list_s_lookups() {
    let (mut core, now, batches) = unknown_members_listed_with(settings());
    core.handle(level(1, "Member100"), now);
    let paused = core.handle(limit(uuid("member100"), 240), now);
    assert!(answers(&mut core, paused, now).contains(&gc(LIMITED)));
    for batch in batches {
        core.handle(limit(batch, 200), now);
    }
    let mut names = Vec::new();
    for second in (240..400).step_by(5) {
        let after = core.handle(Event::Tick, now + Duration::from_secs(second));
        names.extend(fetches(&after).into_iter().flat_map(|fetch| match fetch {
            Fetch::UuidsOfNames(names) => names.clone(),
            other => panic!("{other:?}"),
        }));
    }
    let asked = names.iter().filter(|name| *name == "member100").count();
    assert_eq!(asked, 1, "{names:?}");
}

#[test]
fn a_guild_shows_without_its_master_at_once_during_a_mojang_limit() {
    let (mut core, start) = steve_in_the_guild(settings());
    let asked = core.handle(asks(7), start);
    answers(&mut core, asked, start);
    let now = start + Duration::from_secs(6);
    let found = core.handle(fetched(stone_masons(), &led_by(BOB)), now);
    assert_eq!(fetches(&found), [&names_bob()]);
    // Without the limit, a failed name is asked again after a minute.
    let paused = core.handle(limit(names_bob(), 15), now);
    assert_eq!(sends(paused), [gc(LED_BY_NOBODY)]);
    let reset = now + Duration::from_secs(15);
    let after = core.handle(Event::Tick, reset);
    assert_eq!(fetches(&after), Vec::<&Fetch>::new());
    let asked = core.handle(asks(8), reset);
    assert_eq!(fetches(&asked), [&names_bob()]);
}

// The line still shows the head of its author.
#[test]
fn a_command_in_the_game_is_answered_once_and_its_line_waits_for_its_author() {
    let (mut core, now) = settled_core();
    let reset = now + Duration::from_secs(240);
    core.handle(command_line("!help"), now);
    let paused = core.handle(limit(uuid("steve"), 240), now);
    assert_eq!(answers(&mut core, paused, now), [gc(LIMITED)]);
    let after = core.handle(Event::Tick, reset);
    assert_eq!(fetches(&after), [&uuid("steve")]);
    let named = core.handle(steve(), reset);
    assert_eq!(answers(&mut core, named, reset), []);
}
