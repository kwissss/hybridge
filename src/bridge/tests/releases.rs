use super::panel::panel_press;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

fn reading() -> Settings {
    settings().with_version("0.3.0").with_update_check(true)
}

fn told(version: &str) -> Kept {
    Kept {
        told_release: Some(version.into()),
        ..Kept::default()
    }
}

// A core that sent the first read, and whose bot can post in the log channel.
fn asked(start: impl Start) -> (Core, Instant) {
    let mut core = core_from(start);
    let now = Instant::now();
    assert_eq!(reads(&core.handle(Event::Tick, now)), 1);
    core.handle(bot_access(BotAccess::default()), now);
    (core, now)
}

fn reads(actions: &[Action]) -> usize {
    (actions.iter())
        .filter(|action| matches!(action, Action::Fetch(Fetch::LatestRelease)))
        .count()
}

fn answer(tag: &str) -> Event {
    let body = format!(
        r#"{{"tag_name": "{tag}", "html_url": "https://github.com/kwissss/hybridge/releases/tag/{tag}"}}"#
    );
    fetched(Fetch::LatestRelease, &body)
}

fn failed_read() -> Event {
    Event::Fetched(Fetched {
        fetch: Fetch::LatestRelease,
        result: Err("timed out".into()),
    })
}

// Each alert about a release, without the time in its small line, and each version that the store keeps as told.
fn shown(actions: Vec<Action>) -> (Vec<Card>, Vec<Option<String>>) {
    let (mut alerts, mut stored) = (vec![], vec![]);
    for action in actions {
        match action {
            Action::Alert {
                channel,
                kind: AlertKind::NewRelease,
                role,
                mut card,
                ..
            } => {
                assert_eq!((channel, role), (Some(LOG_CHANNEL), None));
                let small = card.sections.pop().unwrap_or_default();
                assert!(small.starts_with("-# <t:17"), "{small}");
                alerts.push(card);
            }
            Action::Save(Part::ToldRelease(version)) => stored.push(version),
            _ => {}
        }
    }
    (alerts, stored)
}

fn release_card(version: &str) -> Card {
    let facts = [("New version", version), ("Your version", "0.3.0")];
    let mut card = log_card("📰", "New release", GREEN, None, &facts, 0);
    card.sections.pop();
    card.buttons = vec![Button {
        id: format!("https://github.com/kwissss/hybridge/releases/tag/{version}"),
        label: "See what's new",
        kind: ButtonKind::Link,
        emoji: None,
        disabled: false,
    }];
    card
}

fn one_alert() -> (Vec<Card>, Vec<Option<String>>) {
    (vec![release_card("0.4.0")], vec![Some("0.4.0".into())])
}

fn nothing() -> (Vec<Card>, Vec<Option<String>>) {
    (vec![], vec![])
}

#[test]
fn the_bridge_reads_the_latest_release_at_the_start_and_every_24_hours() {
    let mut core = core_from(reading());
    let start = Instant::now();
    let second = Duration::from_secs(1);
    for (after, expected) in [
        (Duration::ZERO, 1),
        (second, 0),
        (DAY - second, 0),
        (DAY, 1),
        (DAY + second, 0),
        (DAY * 2, 1),
    ] {
        let actions = core.handle(Event::Tick, start + after);
        assert_eq!(reads(&actions), expected, "{after:?}");
        core.handle(answer("0.3.0"), start + after);
    }
}

#[test]
fn without_the_update_check_the_bridge_reads_no_release() {
    let mut core = core_from(reading().with_update_check(false));
    let start = Instant::now();
    for days in 0..3 {
        assert_eq!(reads(&core.handle(Event::Tick, start + DAY * days)), 0);
    }
}

#[test]
fn only_a_release_newer_than_the_running_version_gives_an_alert() {
    for (tag, expected) in [
        ("0.4.0", one_alert()),
        ("0.3.0", nothing()),
        ("0.2.9", nothing()),
    ] {
        let (mut core, now) = asked(reading());
        assert_eq!(shown(core.handle(answer(tag), now)), expected, "{tag}");
    }
}

#[test]
fn an_alert_about_a_release_does_not_ping_the_alert_role() {
    let role = NonZeroU64::new(46);
    let (mut core, now) = asked(reading().with_alert_role(role));
    assert_eq!(shown(core.handle(answer("0.4.0"), now)), one_alert());
}

#[test]
fn a_release_gives_one_alert_and_the_next_one_gives_its_own() {
    let (mut core, now) = asked(reading());
    assert_eq!(shown(core.handle(answer("0.4.0"), now)), one_alert());
    assert_eq!(shown(core.handle(Event::Tick, now)), nothing());
    core.handle(Event::Tick, now + DAY);
    assert_eq!(shown(core.handle(answer("0.4.0"), now + DAY)), nothing());
    core.handle(Event::Tick, now + DAY * 2);
    let (alerts, stored) = shown(core.handle(answer("0.10.0"), now + DAY * 2));
    assert_eq!(alerts, [release_card("0.10.0")]);
    assert_eq!(stored, [Some("0.10.0".into())]);
}

#[test]
fn after_a_restart_only_a_release_that_no_alert_told_about_gives_one() {
    for (kept, expected) in [
        ("0.4.0", nothing()),
        ("0.3.0", one_alert()),
        // A release that was taken back.
        ("0.4.1", nothing()),
    ] {
        let (mut core, now) = asked((reading(), told(kept)));
        assert_eq!(shown(core.handle(answer("0.4.0"), now)), expected, "{kept}");
    }
}

#[test]
fn a_failed_read_is_logged_and_the_next_one_comes_a_day_later() {
    let latest = |status, body: &str| fetched_with_limit(Fetch::LatestRelease, status, body, None);
    let unread = |status| vec![Action::LogUnreadRelease { status }];
    let good = r#"{"tag_name": "0.4.0"}"#;
    for (name, event, logged) in [
        // The adapter logs a request that got no answer.
        ("no answer", failed_read(), vec![]),
        ("refused", latest(403, good), unread(403)),
        ("no release", latest(404, good), unread(404)),
        ("server error", latest(500, good), unread(500)),
        ("no JSON", latest(200, "<html>"), unread(200)),
        ("no tag", latest(200, r#"{"name": "0.4.0"}"#), unread(200)),
        ("tag with a letter", answer("v0.4.0"), unread(200)),
        ("pre-release tag", answer("0.4.0-rc.1"), unread(200)),
        ("tag with a sign", answer("+0.4.0"), unread(200)),
    ] {
        let (mut core, now) = asked(reading());
        assert_eq!(core.handle(event, now), logged, "{name}");
        let early = core.handle(Event::Tick, now + DAY - Duration::from_secs(1));
        assert_eq!(reads(&early), 0, "{name}");
        assert_eq!(reads(&core.handle(Event::Tick, now + DAY)), 1, "{name}");
        let actions = core.handle(answer("0.4.0"), now + DAY);
        assert_eq!(shown(actions), one_alert(), "{name}");
    }
}

#[test]
fn a_release_waits_until_the_log_channel_works() {
    let closed = || {
        bot_access(BotAccess {
            channels: [(LOG_CHANNEL, false)].into(),
            ..BotAccess::default()
        })
    };
    for (name, before) in [("unknown access", None), ("no access", Some(closed()))] {
        let mut core = core_from(reading());
        let now = Instant::now();
        core.handle(Event::Tick, now);
        if let Some(access) = before {
            core.handle(access, now);
        }
        assert_eq!(
            shown(core.handle(answer("0.4.0"), now)),
            nothing(),
            "{name}"
        );
        // A failed read leaves the version that waits.
        core.handle(Event::Tick, now + DAY);
        assert_eq!(shown(core.handle(failed_read(), now + DAY)), nothing());
        let works = bot_access(BotAccess::default());
        assert_eq!(shown(core.handle(works, now + DAY)), one_alert(), "{name}");
        assert_eq!(shown(core.handle(Event::Tick, now + DAY)), nothing());
    }
}

#[test]
fn without_a_log_channel_a_release_waits_for_one() {
    let (mut core, now) = asked(reading().with_log_channel(None));
    panel::open(&mut core, now);
    assert_eq!(shown(core.handle(answer("0.4.0"), now)), nothing());
    let pick = panel_press("set:discord.log_channel", &["45"], "b1");
    assert_eq!(shown(core.handle(pick, now)), one_alert());
}

#[test]
fn a_later_read_replaces_the_release_that_waits() {
    for (later, expected) in [("0.4.0", one_alert()), ("0.3.0", nothing())] {
        let mut core = core_from(reading());
        let now = Instant::now();
        core.handle(Event::Tick, now);
        core.handle(answer("0.5.0"), now);
        core.handle(Event::Tick, now + DAY);
        core.handle(answer(later), now + DAY);
        let works = bot_access(BotAccess::default());
        assert_eq!(shown(core.handle(works, now + DAY)), expected, "{later}");
    }
}

#[test]
fn a_stop_reads_no_release() {
    let mut core = core_from(reading());
    let now = Instant::now();
    core.handle(Event::Tick, now);
    core.handle(answer("0.3.0"), now);
    let stop = Event::ShuttingDown(StopReason::Sigterm);
    assert_eq!(reads(&core.handle(stop, now + DAY)), 0);
}
