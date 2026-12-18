use super::auto_links::{MOJANG_STEVE, STEVE};
use super::join_requests::{NOT_BANNED, NOT_LINKED, REQUEST, request_card, request_post};
use super::moderation::{KICKED, OFFICER, officer_slash, press, submit};
use super::*;

const LEFT: &str = "[VIP] Steve left the guild!";

fn departures(actions: Vec<Action>) -> Vec<Departure> {
    actions
        .into_iter()
        .flat_map(|action| match action {
            Action::Save(Part::Departures(departures)) => departures,
            _ => Vec::new(),
        })
        .collect()
}

fn mojang_steve() -> Event {
    fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE)
}

fn steve_left(at: u64, kick: Option<Kick>) -> Departure {
    Departure {
        uuid: STEVE.into(),
        at: std::time::UNIX_EPOCH + Duration::from_secs(at),
        kick,
    }
}

#[test]
fn a_leave_writes_a_departure_by_uuid() {
    let (mut core, now) = ready_core();
    assert_eq!(departures(core.handle(line(LEFT), now)), []);
    // The time is the one of the line, not of Mojang's answer.
    assert_eq!(
        departures(core.handle(mojang_steve(), now + Duration::from_secs(5))),
        [steve_left(1_700_000_002, None)]
    );
}

#[test]
fn a_kick_in_the_game_writes_who_kicked() {
    let (mut core, now) = ready_core();
    core.handle(
        line("[VIP] Steve was kicked from the guild by [MVP++] Boss!"),
        now,
    );
    let by = Kick::Game { by: "Boss".into() };
    assert_eq!(
        departures(core.handle(mojang_steve(), now)),
        [steve_left(1_700_000_002, Some(by))]
    );
}

#[test]
fn a_kick_from_discord_writes_the_officer_and_the_reason() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    core.handle(line(KICKED), now);
    let kick = Kick::Discord {
        officer: OFFICER,
        reason: "spam".into(),
    };
    assert_eq!(
        departures(core.handle(mojang_steve(), now)),
        [steve_left(1_700_000_002, Some(kick))]
    );
}

fn without_key() -> Settings {
    Settings {
        lookups: false,
        ..settings()
    }
}

fn mojang(name: &str) -> Event {
    let body = format!(r#"{{"id":"{STEVE}","name":"{name}"}}"#);
    fetched(Fetch::UuidOfName(name.to_ascii_lowercase()), &body)
}

#[test]
fn a_join_request_shows_the_leaves_and_kicks_of_the_player() {
    let kick = Kick::Discord {
        officer: OFFICER,
        reason: "spam".into(),
    };
    let (mut core, now) = connected_core_with((
        without_key(),
        Kept {
            departures: vec![
                steve_left(1_600_000_000, None),
                steve_left(1_650_000_000, Some(Kick::Game { by: "Boss".into() })),
                steve_left(1_690_000_000, Some(kick)),
            ],
            ..Kept::default()
        },
    ));
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    let history = [
        "🚪 Left the guild on <t:1600000000:f>.",
        "👢 Kicked on <t:1650000000:f> by **Boss** in the game, which shows no reason.",
        "👢 Kicked on <t:1690000000:f> by <@7>. Reason: spam",
    ];
    let mut card = request_card("Steve", &[NOT_LINKED, NOT_BANNED], "", true);
    card.sections.push(history.join("\n"));
    assert_eq!(
        untagged(without_saves(core.handle(mojang_steve(), now))),
        [known(
            untagged_post(Post::Card {
                channel: OFFICER_CHANNEL,
                card,
            }),
            STEVE
        )]
    );
}

// Discord allows 4,000 characters of text in one card, so only the latest leaves show.
#[test]
fn a_long_history_shows_the_latest_five_departures() {
    let leaves = (1..=7)
        .map(|n| steve_left(1_600_000_000 + n, None))
        .collect();
    let (mut core, now) = connected_core_with((
        without_key(),
        Kept {
            departures: leaves,
            ..Kept::default()
        },
    ));
    core.handle(line(REQUEST), now);
    let history = [
        "🚪 Left the guild on <t:1600000003:f>.",
        "🚪 Left the guild on <t:1600000004:f>.",
        "🚪 Left the guild on <t:1600000005:f>.",
        "🚪 Left the guild on <t:1600000006:f>.",
        "🚪 Left the guild on <t:1600000007:f>.",
        "-# 2 earlier departures are not shown.",
    ];
    let mut card = request_card("Steve", &[NOT_LINKED, NOT_BANNED], "", true);
    card.sections.push(history.join("\n"));
    assert_eq!(
        untagged(without_saves(core.handle(mojang_steve(), now))),
        [known(
            untagged_post(Post::Card {
                channel: OFFICER_CHANNEL,
                card,
            }),
            STEVE
        )]
    );
}

#[test]
fn a_player_without_departures_gets_no_history() {
    let alex = Departure {
        uuid: "ec561538f3fd461daff5086b22154bce".into(),
        ..steve_left(1_600_000_000, None)
    };
    let (mut core, now) = connected_core_with((
        without_key(),
        Kept {
            departures: vec![alex],
            ..Kept::default()
        },
    ));
    core.handle(line(REQUEST), now);
    assert_eq!(
        untagged(without_saves(core.handle(mojang_steve(), now))),
        [known(
            request_post("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
            STEVE
        )]
    );
}

// The departure holds only the UUID, so it shows under the newest name without a rewrite.
#[test]
fn a_new_name_after_the_leave_keeps_the_history() {
    let (mut core, now) = ready_core_with(without_key());
    core.handle(line("[VIP] OldSteve left the guild!"), now);
    core.handle(mojang("OldSteve"), now);
    core.handle(line(REQUEST), now);
    let mut card = request_card("Steve", &[NOT_LINKED, NOT_BANNED], "", true);
    card.sections
        .push("🚪 Left the guild on <t:1700000002:f>.".into());
    let actions = core.handle(mojang("Steve"), now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Departures(_)))),
        "{actions:?}"
    );
    assert_eq!(
        untagged(without_saves(actions)),
        [known(
            untagged_post(Post::Card {
                channel: OFFICER_CHANNEL,
                card,
            }),
            STEVE
        )]
    );
}
