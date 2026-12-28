use super::account_leaves;
use super::accounts::link_slash;
use super::auto_links::MOJANG_STEVE;
use super::live_answers::told;
use super::lookups::{answered, answers, prefix_from};
use super::members_page::{fetches, list_of, listed};
use super::*;

const STATUS: Fetch = Fetch::OnlineStatus(STEVE);
const PLAYER: Fetch = Fetch::Player(STEVE);

const OFFLINE: &str = r#"{"success":true,"session":{"online":false}}"#;
const HIDDEN: &str = r#"{"success":true,"player":{"displayname":"Steve"}}"#;
// 2023-11-13 23:49:13 UTC, which is 22 hours, 24 minutes, and 10 seconds before a settled core.
const LOGGED_OUT: &str = r#"{"success":true,"player":{"lastLogout":1699919353123}}"#;

fn session(rest: &str) -> String {
    format!(r#"{{"success":true,"session":{{"online":true{rest}}}}}"#)
}

fn in_skyblock(mode: &str) -> String {
    session(&format!(r#","gameType":"SKYBLOCK","mode":"{mode}""#))
}

fn directory() -> Kept {
    Kept {
        player_names: auto_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

// The actions after an event, with these answers to the requests about Steve.
fn run(core: &mut Core, event: Event, status: &str, player: &str, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(event, now);
    for (fetch, body) in [(STATUS, status), (PLAYER, player)] {
        if actions.contains(&Action::Fetch(fetch.clone())) {
            actions.extend(core.handle(fetched(fetch, body), now));
        }
    }
    actions
}

fn alex_types(text: &str) -> Event {
    line(&format!("Guild > [VIP] Alex [Member]: {text}"))
}

#[test]
fn each_answer_shows_in_the_game_and_in_the_bridge_channel() {
    for (label, status, player, game, bridge) in [
        (
            "in SkyBlock",
            in_skyblock("crimson_isle"),
            HIDDEN,
            "Steve is currently online in SkyBlock (Crimson Isle)",
            "**Steve** is currently online in **SkyBlock** (**Crimson Isle**)",
        ),
        (
            "the spelling of Hypixel's list",
            in_skyblock("crismon_isle"),
            HIDDEN,
            "Steve is currently online in SkyBlock (Crimson Isle)",
            "**Steve** is currently online in **SkyBlock** (**Crimson Isle**)",
        ),
        (
            "on an island",
            in_skyblock("dynamic"),
            HIDDEN,
            "Steve is currently online in SkyBlock (Private Island)",
            "**Steve** is currently online in **SkyBlock** (**Private Island**)",
        ),
        (
            "a mode without a name",
            in_skyblock("new_island"),
            HIDDEN,
            "Steve is currently online in SkyBlock",
            "**Steve** is currently online in **SkyBlock**",
        ),
        (
            "in another game",
            session(r#","gameType":"BEDWARS","mode":"EIGHT_ONE""#),
            HIDDEN,
            "Steve is currently online in Bed Wars",
            "**Steve** is currently online in **Bed Wars**",
        ),
        (
            "an unknown game",
            session(r#","gameType":"NEW_GAME","mode":"dynamic""#),
            HIDDEN,
            "Steve is online.",
            "**Steve** is **online**.",
        ),
        (
            "no game",
            session(""),
            HIDDEN,
            "Steve is online.",
            "**Steve** is **online**.",
        ),
        (
            "offline",
            OFFLINE.into(),
            LOGGED_OUT,
            "Steve was last logged out 22h 24m ago on 2023-11-13 23:49 UTC",
            "**Steve** was last logged out <t:1699919353:R>, <t:1699919353:f>",
        ),
        (
            // Hypixel stored no logouts in its first years.
            "a login without a logout",
            OFFLINE.into(),
            r#"{"success":true,"player":{"lastLogin":1699919353123}}"#,
            "Steve last logged in 22h 24m ago on 2023-11-13 23:49 UTC.",
            "**Steve** last logged in <t:1699919353:R>, <t:1699919353:f>.",
        ),
        (
            "hidden",
            OFFLINE.into(),
            HIDDEN,
            "Steve hides their online status on Hypixel.",
            "Steve hides their online status on Hypixel.",
        ),
        (
            "never on Hypixel",
            OFFLINE.into(),
            r#"{"success":true,"player":null}"#,
            "Steve has never played on Hypixel.",
            "Steve has never played on Hypixel.",
        ),
    ] {
        for asks in [alex_types("!seen Steve"), discord("Alice", "!seen Steve")] {
            let (mut core, now) = settled_core_with(directory());
            let actions = run(&mut core, asks, &status, player, now);
            let (line, post) = told(shown_over_time(&mut core, actions, now));
            assert_eq!(line, format!("gc {game}"), "{label}");
            assert_eq!(post, bridge, "{label}");
        }
    }
}

// Pridge's rules, from formats_default.json of shrimple-guild/pridge at commit 480d447.
#[test]
fn the_online_line_and_the_offline_line_have_the_shapes_of_pridge() {
    let online = in_skyblock("dynamic");
    for (rule, status, parts) in [
        (
            "^(.+) is currently online in (.+)$",
            online.as_str(),
            ["Steve", "SkyBlock (Private Island)"].as_slice(),
        ),
        (
            "^(.+) was last logged out (.+) ago on (.+)$",
            OFFLINE,
            &["Steve", "22h 24m", "2023-11-13 23:49 UTC"],
        ),
    ] {
        let (mut core, now) = settled_core_with(directory());
        let actions = run(
            &mut core,
            alex_types("!seen Steve"),
            status,
            LOGGED_OUT,
            now,
        );
        let sent = answers(&mut core, actions, now);
        let [Action::SendInGame(line)] = sent.as_slice() else {
            panic!("{sent:?}");
        };
        let rule = regex::Regex::new(rule).unwrap();
        let found = (rule.captures(line.strip_prefix("gc ").unwrap())).expect(line);
        let found: Vec<&str> = (found.iter().skip(1))
            .map(|part| part.unwrap().as_str())
            .collect();
        assert_eq!(found, parts);
    }
}

#[test]
fn a_guild_member_whom_the_bridge_sees_online_is_online_also_when_they_hide_it() {
    let (mut core, now) = settled_core_with(directory());
    core.handle(line("Guild > Steve joined."), now);
    let actions = run(
        &mut core,
        prefix_from(7, "!seen Steve"),
        OFFLINE,
        HIDDEN,
        now,
    );
    assert_eq!(fetches(&actions), [&STATUS]);
    assert_eq!(answers(&mut core, actions, now), [gc("Steve is online.")]);
}

// The bridge saw Steve log out, and it keeps that time for the staff.
#[test]
fn a_guild_member_who_hides_their_status_and_is_offline_is_hidden() {
    let (mut core, now) = settled_core_with(directory());
    core.handle(line("Guild > Steve joined."), now);
    core.handle(line("Guild > Steve left."), now);
    let actions = run(
        &mut core,
        prefix_from(7, "!seen Steve"),
        OFFLINE,
        HIDDEN,
        now,
    );
    let hidden = "Steve hides their online status on Hypixel.";
    assert_eq!(answers(&mut core, actions, now), [gc(hidden)]);
}

// The answer in the bridge channel while Hypixel says offline. Without a connection, the line for
// the game waits for 15 seconds, and then only the channel gets the answer.
fn post_about_steve(core: &mut Core, player: &str, now: Instant) -> String {
    let asks = discord("Alice", "!seen Steve");
    let mut actions = run(core, asks, OFFLINE, player, now);
    actions = shown_over_time(core, actions, now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(20)));
    told(actions).1
}

// The bridge connects again and sees Steve online, before the first member list or in it.
fn sees_steve(core: &mut Core, events: Vec<Event>, now: Instant) {
    core.handle(DISCONNECT, now);
    core.handle(RECONNECT, now);
    core.handle(Event::Tick, now + Duration::from_secs(2));
    core.handle(line(REPEAT), now + Duration::from_secs(2));
    core.handle(Event::Tick, now + Duration::from_millis(2500));
    for event in events {
        core.handle(event, now + Duration::from_millis(2500));
    }
}

fn steve_online() -> [(&'static str, Vec<Event>); 3] {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  ", &[true]),
    ]);
    [
        ("login", vec![line("Guild > Steve joined.")]),
        ("chat", vec![line("Guild > [VIP] Steve [Member]: hi")]),
        ("member list", list),
    ]
}

const DISCONNECT: Event = Event::Disconnected(Side::Minecraft);
const RECONNECT: Event = Event::Connected(Side::Minecraft);

// The bridge can miss the logout, so what it saw before says nothing about now.
#[test]
fn a_member_counts_as_online_only_while_the_bridge_sees_the_guild() {
    type Events = fn() -> Vec<Event>;
    let lost: [(&str, Events); 3] = [
        ("disconnect", || vec![DISCONNECT]),
        ("kick", || vec![line(account_leaves::KICKED)]),
        ("reconnect", || vec![DISCONNECT, RECONNECT]),
    ];
    for (label, lost) in lost {
        for (seen, events) in steve_online() {
            let (mut core, now) = settled_core_with(directory());
            sees_steve(&mut core, events, now);
            let at = |seconds| now + Duration::from_secs(seconds);
            assert_eq!(
                post_about_steve(&mut core, HIDDEN, at(3)),
                "**Steve** is **online**.",
                "{label}, {seen}"
            );
            for event in lost() {
                core.handle(event, at(200));
            }
            let later = at(4 * 3600);
            assert_eq!(
                post_about_steve(&mut core, LOGGED_OUT, later),
                "**Steve** was last logged out <t:1699919353:R>, <t:1699919353:f>",
                "{label}, {seen}"
            );
        }
    }
}

#[test]
fn a_name_from_before_a_reconnect_that_mojang_answers_after_it_shows_nobody_online() {
    for (label, events) in steve_online() {
        let (mut core, now) = settled_core();
        sees_steve(&mut core, events, now);
        let later = now + Duration::from_secs(5);
        core.handle(DISCONNECT, later);
        core.handle(RECONNECT, later);
        core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            later,
        );
        assert_eq!(
            post_about_steve(&mut core, HIDDEN, later),
            "Steve hides their online status on Hypixel.",
            "{label}"
        );
    }
}

#[test]
fn a_chat_line_from_before_a_logout_whose_author_mojang_names_after_it_shows_nobody_online() {
    for gone in ["Guild > Steve left.", "[VIP] Steve left the guild!"] {
        let (mut core, now) = settled_core();
        let [.., (_, list)] = steve_online();
        sees_steve(&mut core, list, now);
        let at = |seconds| now + Duration::from_secs(seconds);
        core.handle(line("Guild > [VIP] Steve [Member]: bye"), at(3));
        core.handle(line(gone), at(4));
        let named = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
        core.handle(named, at(5));
        assert_eq!(
            post_about_steve(&mut core, LOGGED_OUT, at(6)),
            "**Steve** was last logged out <t:1699919353:R>, <t:1699919353:f>",
            "{gone}"
        );
    }
}

// A login that the bridge sees is newer than the kept answer.
#[test]
fn a_guild_member_who_logs_in_after_the_answer_is_online() {
    let (mut core, now) = settled_core_with(directory());
    run(
        &mut core,
        prefix_from(7, "!seen Steve"),
        OFFLINE,
        LOGGED_OUT,
        now,
    );
    let later = now + Duration::from_secs(10);
    core.handle(line("Guild > Steve joined."), later);
    let actions = core.handle(prefix_from(8, "!seen Steve"), later);
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    let sent = answers(&mut core, actions, later);
    assert_eq!(sent.last(), Some(&gc("Steve is online.")));
}

#[test]
fn an_answer_counts_for_a_minute() {
    let online = in_skyblock("hub");
    for (status, player, requests, first, second) in [
        (
            online.as_str(),
            HIDDEN,
            [&STATUS].as_slice(),
            "Steve is currently online in SkyBlock (Hub)",
            "Steve is currently online in SkyBlock (Hub)",
        ),
        (
            OFFLINE,
            LOGGED_OUT,
            &[&STATUS, &PLAYER],
            "Steve was last logged out 22h 24m ago on 2023-11-13 23:49 UTC",
            "Steve was last logged out 22h 25m ago on 2023-11-13 23:49 UTC",
        ),
        ("{}", HIDDEN, &[&STATUS], UNAVAILABLE, UNAVAILABLE),
        (OFFLINE, "{}", &[&STATUS, &PLAYER], UNAVAILABLE, UNAVAILABLE),
    ] {
        let (mut core, now) = settled_core_with(directory());
        let actions = run(
            &mut core,
            prefix_from(7, "!seen Steve"),
            status,
            player,
            now,
        );
        assert_eq!(fetches(&actions), requests, "{first}");
        assert_eq!(answers(&mut core, actions, now), [gc(first)]);
        let at = |second| now + Duration::from_secs(second);
        let actions = core.handle(prefix_from(8, "!seen Steve"), at(59));
        assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{first}");
        assert_eq!(answers(&mut core, actions, at(59)), [gc(second)]);
        let actions = core.handle(prefix_from(9, "!seen Steve"), at(65));
        assert_eq!(fetches(&actions), [&STATUS], "{first}");
    }
}

const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";

#[test]
fn a_question_during_another_one_shares_its_requests() {
    let (mut core, now) = settled_core_with(directory());
    let mut actions = core.handle(prefix_from(7, "!seen Steve"), now);
    actions.extend(core.handle(prefix_from(8, "!seen Steve"), now));
    actions.extend(core.handle(fetched(STATUS, OFFLINE), now));
    actions.extend(core.handle(prefix_from(9, "!seen Steve"), now));
    actions.extend(core.handle(fetched(PLAYER, HIDDEN), now));
    assert_eq!(fetches(&actions), [&STATUS, &PLAYER]);
    let hidden = || gc("Steve hides their online status on Hypixel.");
    let sent = answers(&mut core, actions, now);
    assert_eq!(sent, [hidden(), hidden(), hidden()]);
}

#[test]
fn seen_and_a_link_by_profile_about_one_player_both_get_their_answer() {
    let link = || link_slash(9, "t1", &["Steve"]);
    let seen = || prefix_from(7, "!seen Steve");
    let body = r#"{"success":true,"player":{"lastLogout":1699919353123,
        "socialMedia":{"links":{"DISCORD":"alice"}}}}"#;
    for link_first in [true, false] {
        let (mut core, now) = settled_core_with(directory());
        let mut actions = Vec::new();
        if link_first {
            actions.extend(core.handle(link(), now));
        }
        actions.extend(core.handle(seen(), now));
        actions.extend(core.handle(fetched(STATUS, OFFLINE), now));
        if !link_first {
            actions.extend(core.handle(link(), now));
        }
        let requests = fetches(&actions);
        assert_eq!(
            requests.iter().filter(|fetch| ***fetch == PLAYER).count(),
            1
        );
        actions.extend(core.handle(fetched(PLAYER, body), now));
        let linked = Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Link", "You are linked to Steve.", GREEN),
        };
        assert!(actions.contains(&linked), "{link_first}: {actions:?}");
        let line = "Steve was last logged out 22h 24m ago on 2023-11-13 23:49 UTC";
        assert_eq!(answers(&mut core, actions, now), [gc(line)], "{link_first}");
    }
}

#[test]
fn a_question_that_cannot_be_asked_says_why() {
    let no_key = "Lookups need a Hypixel API key. Ask an admin to set one.";
    for (settings, command, expected) in [
        (
            settings(),
            "!seen",
            "Name a player, for example !seen PolarBlunk.",
        ),
        (
            settings().with_command_prefix("?".into()),
            "?seen",
            "Name a player, for example ?seen PolarBlunk.",
        ),
        (settings().with_lookups(false), "!seen Steve", no_key),
        (settings(), "!seen a/b", "That is not a valid player name."),
    ] {
        for asks in [alex_types(command), prefix_from(7, command)] {
            let (mut core, now) = settled_core_with((settings.clone(), directory()));
            let actions = core.handle(asks, now);
            assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{command}");
            assert_eq!(
                answers(&mut core, actions, now),
                [gc(expected)],
                "{command}"
            );
        }
    }
}

#[test]
fn a_failed_request_gets_the_answer_of_other_lookups() {
    for (label, status, body) in [
        ("an outage", 502, "<html>Bad Gateway</html>"),
        (
            "a refused key",
            403,
            r#"{"success":false,"cause":"Invalid API key"}"#,
        ),
        ("a failure with status 200", 200, r#"{"success":false}"#),
        (
            "a status without its answer",
            200,
            r#"{"success":true,"session":null}"#,
        ),
    ] {
        let (mut core, now) = settled_core_with(directory());
        core.handle(prefix_from(7, "!seen Steve"), now);
        let actions = core.handle(answered(STATUS, status, body), now);
        let alerts = (actions.iter()).filter(|action| matches!(action, Action::Alert { .. }));
        assert_eq!(alerts.count(), usize::from(status == 403), "{label}");
        assert_eq!(
            answers(&mut core, actions, now),
            [gc(UNAVAILABLE)],
            "{label}"
        );
    }
}

#[test]
fn the_text_in_the_bridge_channel_escapes_the_name_and_gives_way_to_the_filter() {
    let logged_out = "was last logged out";
    for (filtered, expected) in [
        (
            "badword",
            format!("**\\_Alex\\_** {logged_out} <t:1699919353:R>, <t:1699919353:f>"),
        ),
        (
            "1699919353",
            format!("**\\_Alex\\_** {logged_out} **22h 24m** ago on 2023-11-13 23:49 UTC"),
        ),
    ] {
        let kept = Kept {
            player_names: vec![PlayerName {
                uuid: STEVE,
                name: "_Alex_".into(),
                at: wall(0),
            }],
            ..Kept::default()
        };
        let settings = settings().with_filtered_words(vec![filtered.into()]);
        let (mut core, now) = settled_core_with((settings, kept));
        let actions = run(
            &mut core,
            discord("Alice", "!seen _Alex_"),
            OFFLINE,
            LOGGED_OUT,
            now,
        );
        let (_, post) = told(shown_over_time(&mut core, actions, now));
        assert_eq!(post, expected);
    }
}
