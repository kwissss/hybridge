// How long a connection was gone, in the alert about the new one.
use super::logout::admin_slash;
use super::moderation::{press, submit};
use super::*;

const LOST: Event = Event::Disconnected(Side::Minecraft);
const BACK: Event = Event::Connected(Side::Minecraft);
const NO_DISCORD: Event = Event::Disconnected(Side::Discord);
const DISCORD_BACK: Event = Event::Connected(Side::Discord);

// Both sides were up at the tests' wall start.
fn online() -> (Core, Instant) {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(DISCORD_BACK, now);
    core.handle(account_login("Steve"), now);
    core.handle(BACK, now);
    (core, now)
}

// The header and the fact "Offline" of each alert about a new connection, after these events at
// these seconds.
fn offline(core: &mut Core, now: Instant, events: Vec<(Event, u64)>) -> Vec<(String, String)> {
    let mut times = Vec::new();
    for (event, second) in events {
        for action in core.handle(event, now + Duration::from_secs(second)) {
            if let Action::Alert {
                kind: AlertKind::Connected,
                card,
                ..
            } = action
            {
                let facts = facts_of(&card);
                let time = facts.into_iter().find(|(name, _)| name == "Offline");
                let header = card.sections[0]
                    .trim_start_matches("🟢\u{2002}")
                    .to_string();
                times.push((header, time.expect("the time is there").1));
            }
        }
    }
    times
}

const HYPIXEL: &str = "**Connected to Hypixel**";
const DISCORD: &str = "**Connected to Discord**";

fn from_to(header: &str, from: u64, to: u64, style: &str) -> (String, String) {
    let at = |second| format!("<t:{}:{style}>", 1_700_000_000 + second);
    (header.into(), format!("{} to {}", at(from), at(to)))
}

#[test]
fn hypixel_alone_has_the_time_from_the_loss_and_the_next_outage_only_its_own() {
    let (mut core, now) = online();
    assert_eq!(
        offline(
            &mut core,
            now,
            vec![
                (LOST, 100),
                (LOST, 200),
                (BACK, 334),
                (LOST, 400),
                (BACK, 405)
            ]
        ),
        [
            from_to(HYPIXEL, 100, 334, "T"),
            from_to(HYPIXEL, 400, 405, "T")
        ]
    );
}

#[test]
fn discord_alone_has_the_time_from_the_loss_and_not_from_its_alert() {
    let (mut core, now) = online();
    assert_eq!(
        offline(
            &mut core,
            now,
            vec![
                (NO_DISCORD, 100),
                (Event::Tick, 130),
                (DISCORD_BACK, 200),
                // A short break posts nothing, and the next outage leaves it out.
                (NO_DISCORD, 300),
                (Event::Tick, 329),
                (DISCORD_BACK, 329),
                (NO_DISCORD, 400),
                (Event::Tick, 430),
                (DISCORD_BACK, 431),
            ]
        ),
        [
            from_to(DISCORD, 100, 200, "T"),
            from_to(DISCORD, 400, 431, "T")
        ]
    );
}

#[test]
fn each_side_of_an_outage_of_both_has_its_own_time() {
    let (mut core, now) = online();
    assert_eq!(
        offline(
            &mut core,
            now,
            vec![
                (NO_DISCORD, 100),
                (LOST, 110),
                (Event::Tick, 130),
                (DISCORD_BACK, 200),
                (BACK, 250),
            ]
        ),
        [
            from_to(DISCORD, 100, 200, "T"),
            from_to(HYPIXEL, 110, 250, "T")
        ]
    );
}

#[test]
fn a_time_of_a_day_or_more_shows_the_dates() {
    const DAY: u64 = 86_400;
    for (seconds, style) in [(DAY - 1, "T"), (DAY, "f"), (3 * DAY, "f")] {
        let (mut core, now) = online();
        assert_eq!(
            offline(&mut core, now, vec![(LOST, 10), (BACK, 10 + seconds)]),
            [from_to(HYPIXEL, 10, 10 + seconds, style)]
        );
    }
}

#[test]
fn a_reconnect_or_a_logout_by_an_admin_has_its_time_too() {
    let (mut core, now) = online();
    core.handle(admin_slash("reconnect", "t1"), now);
    assert_eq!(
        offline(&mut core, now, vec![(LOST, 10), (BACK, 20)]),
        [from_to(HYPIXEL, 10, 20, "T")]
    );
    let later = now + Duration::from_secs(100);
    core.handle(admin_slash("logout", "t2"), later);
    core.handle(press("confirm:600", "b1"), later);
    core.handle(submit("Steve"), later);
    assert_eq!(
        offline(
            &mut core,
            now,
            vec![
                (LOST, 110),
                // The adapter confirms the logout.
                (LOST, 111),
                (account_login("Alex"), 190),
                (BACK, 200),
            ]
        ),
        [from_to(HYPIXEL, 110, 200, "T")]
    );
}
