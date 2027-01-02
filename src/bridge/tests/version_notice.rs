use super::*;

// What members see, in order.
fn shown(actions: Vec<Action>) -> Vec<String> {
    without_saves(actions)
        .into_iter()
        .filter_map(|action| match action {
            Action::SendInGame(line) if line.starts_with("gc ") => Some(line),
            Action::PostCard { card, .. } => Some(card.sections.join("\n")),
            _ => None,
        })
        .collect()
}

fn version_saves(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Save(Part::AnnouncedVersion(_))))
        .collect()
}

fn saved(version: &str) -> Action {
    Action::Save(Part::AnnouncedVersion(Some(version.into())))
}

fn core_after(announced: Option<&str>, running: &'static str) -> Core {
    let kept = Kept {
        announced_version: announced.map(Into::into),
        ..Kept::default()
    };
    core_from((settings().with_version(running), kept))
}

// Handles each event at its second after the start.
fn over_time(core: &mut Core, start: Instant, events: Vec<(u64, Event)>) -> Vec<Action> {
    events
        .into_iter()
        .flat_map(|(second, event)| {
            with_header(event)
                .into_iter()
                .map(move |event| (second, event))
        })
        .flat_map(|(second, event)| core.handle(event, start + Duration::from_secs(second)))
        .collect()
}

const MUTED: &str = "Your mute will expire in 6d 23h 59m";
const PLAIN_NOTICE: &str = "-# 🟢\u{2002}Bridge is online.";
const PLAIN_LINE: &str = "gc Bridge is online.";
const UPDATE_NOTICE: &str = "-# 🟢\u{2002}Bridge is online. Updated to version 0.1.4";
const UPDATE_LINE: &str = "gc Bridge is online. Updated to version 0.1.4";

#[test]
fn an_update_shows_once_in_each_place_when_hypixel_connects_first() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let start = Instant::now();
    let hypixel = vec![(0, Event::Connected(Side::Minecraft)), (2, Event::Tick)];
    let actions = over_time(&mut core, start, hypixel);
    assert_eq!(version_saves(&actions), [&saved("0.1.4")]);
    assert_eq!(shown(actions), [UPDATE_LINE]);
    let discord = vec![(3, Event::Connected(Side::Discord))];
    let actions = over_time(&mut core, start, discord);
    assert_eq!(version_saves(&actions), Vec::<&Action>::new());
    assert_eq!(shown(actions), [UPDATE_NOTICE]);
}

#[test]
fn an_update_shows_once_in_each_place_when_discord_connects_first() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let start = Instant::now();
    let both = vec![
        (0, Event::Connected(Side::Discord)),
        (1, Event::Connected(Side::Minecraft)),
    ];
    let actions = over_time(&mut core, start, both);
    assert_eq!(version_saves(&actions), [&saved("0.1.4")]);
    assert_eq!(shown(actions), [UPDATE_NOTICE]);
    let actions = over_time(&mut core, start, vec![(3, Event::Tick)]);
    assert_eq!(version_saves(&actions), Vec::<&Action>::new());
    assert_eq!(shown(actions), [UPDATE_LINE]);
}

#[test]
fn a_reconnect_and_a_later_speak_check_after_an_update_show_the_plain_text() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let start = Instant::now();
    let update = vec![
        (0, Event::Connected(Side::Minecraft)),
        (0, Event::Connected(Side::Discord)),
        (2, Event::Tick),
        (2, echo("Bridge is online. Updated to version 0.1.4")),
        (3, Event::Tick),
    ];
    let actions = over_time(&mut core, start, update);
    assert_eq!(version_saves(&actions), [&saved("0.1.4")]);
    assert_eq!(shown(actions), [UPDATE_NOTICE, UPDATE_LINE]);
    let reconnect = vec![
        (10, Event::Disconnected(Side::Minecraft)),
        (20, Event::Connected(Side::Minecraft)),
        (22, Event::Tick),
        (22, line(MUTED)),
    ];
    let actions = over_time(&mut core, start, reconnect);
    assert_eq!(version_saves(&actions), Vec::<&Action>::new());
    assert_eq!(
        shown(actions),
        ["-# ⚫\u{2002}Bridge is offline.", PLAIN_NOTICE, PLAIN_LINE]
    );
    let speak_check = (320..330).map(|second| (second, Event::Tick)).collect();
    let actions = over_time(&mut core, start, speak_check);
    assert_eq!(version_saves(&actions), Vec::<&Action>::new());
    assert_eq!(shown(actions), [PLAIN_LINE]);
}

#[test]
fn only_a_higher_version_than_the_stored_one_shows() {
    let plain = [PLAIN_NOTICE, PLAIN_LINE];
    let cases = [
        (
            "new install, or no stored version",
            None,
            "0.1.4",
            plain,
            Some("0.1.4"),
        ),
        ("restart", Some("0.1.4"), "0.1.4", plain, None),
        ("downgrade", Some("0.1.5"), "0.1.4", plain, Some("0.1.4")),
        (
            "downgrade from two digits",
            Some("0.1.10"),
            "0.1.9",
            plain,
            Some("0.1.9"),
        ),
        (
            "update to two digits",
            Some("0.1.9"),
            "0.1.10",
            [
                "-# 🟢\u{2002}Bridge is online. Updated to version 0.1.10",
                "gc Bridge is online. Updated to version 0.1.10",
            ],
            Some("0.1.10"),
        ),
        (
            "stored text that is no version",
            Some("latest"),
            "0.1.4",
            plain,
            Some("0.1.4"),
        ),
    ];
    for (name, announced, running, expected, save) in cases {
        let mut core = core_after(announced, running);
        let events = vec![
            (0, Event::Connected(Side::Discord)),
            (0, Event::Connected(Side::Minecraft)),
            (2, Event::Tick),
        ];
        let actions = over_time(&mut core, Instant::now(), events);
        let save = save.map(saved);
        assert_eq!(
            version_saves(&actions),
            save.iter().collect::<Vec<_>>(),
            "{name}"
        );
        assert_eq!(shown(actions), expected, "{name}");
    }
}

#[test]
fn a_new_core_compares_with_the_version_of_the_build() {
    let kept = Kept {
        announced_version: Some("0.0.1".into()),
        ..Kept::default()
    };
    let mut core = core_from(kept);
    let events = vec![(0, Event::Connected(Side::Minecraft)), (2, Event::Tick)];
    let actions = over_time(&mut core, Instant::now(), events);
    assert_eq!(version_saves(&actions), [&saved(VERSION)]);
    assert_eq!(
        shown(actions),
        [format!("gc Bridge is online. Updated to version {VERSION}")]
    );
}

// The online line still waits behind `limbo` when the bridge stops.
#[test]
fn a_stop_before_both_texts_saves_no_version() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let events = vec![
        (0, Event::Connected(Side::Minecraft)),
        (1, Event::ShuttingDown(StopReason::Sigterm)),
    ];
    let actions = over_time(&mut core, Instant::now(), events);
    assert_eq!(version_saves(&actions), Vec::<&Action>::new());
    assert_eq!(shown(actions), Vec::<String>::new());
}

#[test]
fn without_a_guild_channel_the_line_in_the_game_saves_the_version() {
    let kept = Kept {
        announced_version: Some("0.1.3".into()),
        ..Kept::default()
    };
    let settings = settings().with_version("0.1.4").with_guild_channel(None);
    let mut core = core_from((settings, kept));
    let events = vec![
        (0, Event::Connected(Side::Discord)),
        (0, Event::Connected(Side::Minecraft)),
        (2, Event::Tick),
    ];
    let actions = over_time(&mut core, Instant::now(), events);
    assert_eq!(version_saves(&actions), [&saved("0.1.4")]);
    assert_eq!(shown(actions), [UPDATE_LINE]);
}

#[test]
fn hypixels_answer_to_the_line_with_the_version_shows_whether_the_account_can_speak() {
    let cases = [
        (
            "echo",
            echo("Bridge is online. Updated to version 0.1.4"),
            vec!["gc Alice: hi"],
            None,
        ),
        (
            "mute",
            line(MUTED),
            vec!["gc Alice: hi"],
            Some(AccountState::Muted),
        ),
    ];
    for (name, answer, sent, state) in cases {
        let mut core = core_after(Some("0.1.3"), "0.1.4");
        let start = Instant::now();
        let at = |second| start + Duration::from_secs(second);
        core.handle(account_login("TIDEWATERRRRRRRR"), at(0));
        logs_in(&mut core, at(0));
        let actions = core.handle(Event::Tick, at(2));
        assert_eq!(version_saves(&actions), [&saved("0.1.4")], "{name}");
        assert_eq!(shown(actions), [UPDATE_LINE], "{name}");
        let actions = core.handle(answer, at(2));
        let set = actions.iter().find_map(|action| match action {
            Action::SetAccountState(state) => Some(*state),
            _ => None,
        });
        assert_eq!(set, state, "{name}");
        // Nothing of the echo shows on Discord, and the next line goes without the wait for
        // an answer.
        assert_eq!(shown(actions), Vec::<String>::new(), "{name}");
        core.handle(discord("Alice", "hi"), at(3));
        assert_eq!(shown(core.handle(Event::Tick, at(4))), sent, "{name}");
    }
}

// The account joins a guild while the online line of the login still waits at the front.
#[test]
fn no_second_online_line_waits_behind_the_line_with_the_version() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let mut events = vec![(0, Event::Connected(Side::Minecraft)), (0, you_joined())];
    events.extend((1..15).map(|second| (second, Event::Tick)));
    let actions = over_time(&mut core, Instant::now(), events);
    assert_eq!(version_saves(&actions), [&saved("0.1.4")]);
    assert_eq!(shown(actions), [UPDATE_LINE]);
}

// A Discord member's display name starts their line in the game. It waits first when the account
// joins a guild.
#[test]
fn a_members_line_that_waits_first_does_not_replace_the_online_line() {
    let (mut core, now) = ready_core();
    let events = vec![
        (0, discord("Alice", "hi")),
        (0, discord("Bridge is online.", "hi")),
        (0, echo("Alice: hi")),
        (0, line(ACCOUNT_JOINED)),
        (1, Event::Tick),
        (2, Event::Tick),
        (2, echo("Bridge is online.")),
        (3, Event::Tick),
    ];
    assert_eq!(
        shown(over_time(&mut core, now, events)),
        ["gc Alice: hi", PLAIN_LINE, "gc Bridge is online.: hi"]
    );
}

// The line waits last when the check whether a muted account can speak again is due.
#[test]
fn a_members_line_that_waits_last_does_not_replace_the_speak_check() {
    let mut core = core_after(Some("0.1.4"), "0.1.4");
    let mut events = vec![
        (0, Event::Connected(Side::Minecraft)),
        (2, Event::Tick),
        (2, line(MUTED)),
        (3, Event::Tick),
        (300, discord_with_id(1, "hi")),
        (300, discord("Bridge is online.", "hi")),
    ];
    events.extend((301..310).map(|second| (second, Event::Tick)));
    assert_eq!(
        shown(over_time(&mut core, Instant::now(), events)),
        [
            PLAIN_LINE,
            "gc Alice: hi",
            "gc Bridge is online.: hi",
            PLAIN_LINE
        ]
    );
}

#[test]
fn a_reconnect_before_the_online_line_goes_out_still_names_the_version_once() {
    let cases = [
        ("login", vec![]),
        // The member list read waits ahead of the online line.
        ("join", vec![(0, you_joined())]),
    ];
    for (name, before_the_drop) in cases {
        let mut core = core_after(Some("0.1.3"), "0.1.4");
        let mut events = vec![(0, Event::Connected(Side::Minecraft))];
        events.extend(before_the_drop);
        events.push((0, Event::Disconnected(Side::Minecraft)));
        events.push((10, Event::Connected(Side::Minecraft)));
        events.extend((11..30).map(|second| (second, Event::Tick)));
        let actions = over_time(&mut core, Instant::now(), events);
        assert_eq!(version_saves(&actions), [&saved("0.1.4")], "{name}");
        assert_eq!(shown(actions), [UPDATE_LINE], "{name}");
    }
}

#[test]
fn a_line_with_the_version_that_hypixel_refuses_for_speed_goes_again_with_it() {
    let mut core = core_after(Some("0.1.3"), "0.1.4");
    let events = vec![
        (0, Event::Connected(Side::Minecraft)),
        (2, Event::Tick),
        (2, line(TOO_FAST)),
        (3, Event::Tick),
    ];
    assert_eq!(
        shown(over_time(&mut core, Instant::now(), events)),
        [UPDATE_LINE, UPDATE_LINE]
    );
}
