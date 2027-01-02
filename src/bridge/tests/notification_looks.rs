use super::head_emojis::{head, listed, uploaded};
use super::head_places::{blank_uploaded, edits, heads_core, inline, message, shown, uploads};
use super::members_page::BRIDGE_ACCOUNT;
use super::moderation::{officer_slash, press, submit};
use super::*;

// With each "<steve>" and "<alex>" that the bridge knows as the head, and without the others.
// The wide space follows a head at the start, and a normal one a head inside the line.
fn with_heads(text: &str, known: &[&str]) -> String {
    let heads = [("steve", STEVE, 77), ("alex", ALEX, 78)];
    heads
        .into_iter()
        .fold(text.to_owned(), |text, (name, uuid, id)| {
            let place = format!("<{name}> ");
            if !known.contains(&name) {
                return text.replace(&place, "");
            }
            match text.strip_prefix(&place) {
                Some(rest) => head(uuid, id) + rest,
                None => text.replace(&place, &inline(uuid, id)),
            }
        })
}

fn knows(names: &[&str]) -> Kept {
    let players = [
        ("steve", (STEVE, "Steve", 1_600_000_000)),
        ("alex", (ALEX, "Alex", 1_600_000_000)),
    ];
    let known: Vec<_> = (players.into_iter())
        .filter_map(|(name, row)| names.contains(&name).then_some(row))
        .collect();
    seen_members(&known)
}

// The line of the game, the player whom the bridge looks up, and the text on Discord.
const LOOKS: [(&str, &str, &str); 20] = [
    (
        "[VIP] Steve was promoted from Member to Officer",
        "steve",
        "<steve> **[VIP] Steve** was promoted from Member to Officer",
    ),
    (
        "Steve was promoted from _New_ to Top Dog",
        "steve",
        "<steve> **Steve** was promoted from \\_New\\_ to Top Dog",
    ),
    (
        "[VIP] Steve was demoted from Officer to Member",
        "steve",
        "<steve> **[VIP] Steve** was demoted from Officer to Member",
    ),
    (
        "Steve was demoted from Officer to Member",
        "steve",
        "<steve> **Steve** was demoted from Officer to Member",
    ),
    (
        "[VIP] Steve left the guild!",
        "steve",
        "<steve> **[VIP] Steve** left the guild!",
    ),
    (
        "Steve left the guild!",
        "steve",
        "<steve> **Steve** left the guild!",
    ),
    (
        "[VIP] Steve was kicked from the guild by [MVP+] Alex!",
        "steve",
        "<steve> **[VIP] Steve** was kicked from the guild by <alex> [MVP+] Alex!",
    ),
    (
        "Steve was kicked from the guild by Alex!",
        "steve",
        "<steve> **Steve** was kicked from the guild by <alex> Alex!",
    ),
    (
        "[MVP+] Alex has muted the guild chat for 30m",
        "alex",
        "<alex> [MVP+] Alex muted the guild chat for **30m**",
    ),
    (
        "Alex has muted the guild chat for 1h 30m",
        "alex",
        "<alex> Alex muted the guild chat for **1h 30m**",
    ),
    (
        "[MVP+] Alex has unmuted the guild chat!",
        "alex",
        "<alex> [MVP+] Alex unmuted the guild chat",
    ),
    (
        "Alex has unmuted the guild chat!",
        "alex",
        "<alex> Alex unmuted the guild chat",
    ),
    (
        "[MVP+] Alex transferred Guild Master rank to [VIP] Steve",
        "steve",
        "<alex> [MVP+] Alex transferred Guild Master rank to <steve> **[VIP] Steve**",
    ),
    (
        "Alex transferred Guild Master rank to Steve",
        "steve",
        "<alex> Alex transferred Guild Master rank to <steve> **Steve**",
    ),
    (
        "[MVP+] Alex gifted 30 Days of MVP++ to Steve!",
        "steve",
        "<alex> [MVP+] Alex gifted 30 Days of MVP++ to <steve> **Steve**!",
    ),
    (
        "Guild > Alex gifted the MVP+ rank to Steve!",
        "steve",
        "<alex> Alex gifted the MVP+ rank to <steve> **Steve**!",
    ),
    (
        "Guild > [MVP+] Alex enabled the chat throttle! You can only send messages every 10 seconds",
        "alex",
        "<alex> [MVP+] Alex turned on slow chat: one message every **10 seconds**",
    ),
    (
        "Guild > Alex enabled the chat throttle! You can only send messages every 10 seconds",
        "alex",
        "<alex> Alex turned on slow chat: one message every **10 seconds**",
    ),
    (
        "Guild > [MVP+] Alex disabled the chat throttle!",
        "alex",
        "<alex> [MVP+] Alex turned off slow chat",
    ),
    (
        "Guild > Alex disabled the chat throttle!",
        "alex",
        "<alex> Alex turned off slow chat",
    ),
];

#[test]
fn a_notification_shows_the_heads_of_the_players_whom_the_bridge_knows() {
    for (text, looked_up, expected) in LOOKS {
        for known in [
            vec!["steve", "alex"],
            vec!["steve"],
            vec!["alex"],
            Vec::new(),
        ] {
            let heads = [(STEVE.as_str(), 77), (ALEX.as_str(), 78)];
            let (mut core, now) = heads_core(knows(&known), &heads);
            let mut actions = core.handle(line(text), now);
            let asked: Vec<Fetch> = (actions.iter())
                .filter_map(|action| match action {
                    Action::Fetch(fetch @ (Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_))) => {
                        Some(fetch.clone())
                    }
                    _ => None,
                })
                .collect();
            // The record of a kick names the kicker, whom the bridge looks up once it knows the
            // player who was kicked.
            let wanted = match text.contains(" was kicked ") {
                true => vec!["steve", "alex"],
                false => vec![looked_up],
            };
            let unknown = wanted.into_iter().find(|name| !known.contains(name));
            let lookups: Vec<Fetch> = (unknown.into_iter())
                .map(|name| Fetch::UuidOfName(name.into()))
                .collect();
            assert_eq!(asked, lookups, "{text} {known:?}");
            if !known.contains(&looked_up) {
                actions.extend(core.handle(no_player(looked_up), now));
            }
            let expected = with_heads(expected, &known);
            assert_eq!(shown(&actions), [expected], "{text} {known:?}");
        }
    }
}

#[test]
fn news_about_the_whole_guild_has_its_number_in_bold() {
    for (text, expected) in [
        (
            "The Guild has reached Level 12!",
            "The guild has reached level **12**!",
        ),
        (
            "GUILD QUEST TIER 2 COMPLETED!",
            "Guild quest tier **2** completed!",
        ),
    ] {
        let (mut core, now) = heads_core(knows(&[]), &[]);
        assert_eq!(shown(&core.handle(line(text), now)), [expected], "{text}");
    }
}

#[test]
fn an_officer_on_discord_has_no_head_and_no_rank() {
    let cases = [
        (
            "promote",
            vec!["Steve"],
            "[VIP] Steve was promoted from Member to Officer",
            "<steve> **[VIP] Steve** was promoted from Member to Officer by Alice (Discord)",
        ),
        (
            "setrank",
            vec!["Steve", "Officer"],
            "Steve was promoted from Member to Officer",
            "<steve> **Steve** was promoted from Member to Officer by Alice (Discord)",
        ),
        (
            "demote",
            vec!["Steve"],
            "[VIP] Steve was demoted from Officer to Member",
            "<steve> **[VIP] Steve** was demoted from Officer to Member by Alice (Discord)",
        ),
        (
            "kick",
            vec!["Steve", "spam"],
            "[VIP] Steve was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!",
            "<steve> **[VIP] Steve** was kicked from the guild by Alice (Discord)!",
        ),
        (
            "kick",
            vec!["Steve", "spam"],
            "Steve was kicked from the guild by TIDEWATERRRRRRRR!",
            "<steve> **Steve** was kicked from the guild by Alice (Discord)!",
        ),
        (
            "mute",
            vec!["everyone", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted the guild chat for 1h",
            "Alice (Discord) muted the guild chat for **1h**",
        ),
        (
            "unmute",
            vec!["everyone"],
            "TIDEWATERRRRRRRR has unmuted the guild chat!",
            "Alice (Discord) unmuted the guild chat",
        ),
        (
            "slow",
            vec![],
            "Guild > [VIP+] TIDEWATERRRRRRRR enabled the chat throttle! You can only send messages every 10 seconds",
            "Alice (Discord) turned on slow chat: one message every **10 seconds**",
        ),
        (
            "slow",
            vec![],
            "Guild > TIDEWATERRRRRRRR disabled the chat throttle!",
            "Alice (Discord) turned off slow chat",
        ),
        // A form that the bridge cannot take apart.
        (
            "slow",
            vec![],
            "Guild > [VIP+] TIDEWATERRRRRRRR enabled the chat throttle!",
            "**Alice (Discord) enabled the chat throttle!**",
        ),
    ];
    for (command, arguments, reply, expected) in cases {
        let (mut core, now) = ranked_core_with(ranked_kept());
        let heads = [(STEVE.as_str(), 77), (BRIDGE_ACCOUNT.as_str(), 79)];
        core.handle(listed(&heads), now);
        core.handle(blank_uploaded(), now);
        core.handle(officer_slash(command, &arguments, "t1"), now);
        if command == "kick" {
            core.handle(press("confirm:600", "b1"), now);
            core.handle(submit("Steve"), now);
        }
        let actions = core.handle(line(reply), now);
        let expected = with_heads(expected, &["steve"]);
        assert_eq!(shown(&actions), [expected], "{command}: {reply}");
    }
}

#[test]
fn a_notification_in_an_unknown_form_shows_as_it_came() {
    let cases = [
        ("[VIP] Steve was promoted from Member", "<steve> "),
        ("[VIP] Steve was demoted from Officer", "<steve> "),
        ("The old Steve was promoted from Member to Officer", ""),
        ("[VIP] Steve left the guild! Bye", "<steve> "),
        (
            "[VIP] Steve was kicked from the guild by the staff!",
            "<steve> ",
        ),
        ("[MVP+] Alex has muted the guild chat for now", "<alex> "),
        ("[MVP+] Alex has unmuted the guild chat! Hi", "<alex> "),
        (
            "[MVP+] Alex transferred Guild Master rank to [VIP] Steve today",
            "<steve> ",
        ),
        ("[MVP+] Alex gifted the MVP+ rank to 3 players!", ""),
        ("[MVP+] Alex gifted the best rank to Steve", "<steve> "),
        ("[MVP+] Alex enabled the chat throttle!", "<alex> "),
        (
            "[MVP+] Alex enabled the chat throttle! You can only send messages every now and then",
            "<alex> ",
        ),
        ("[MVP+] Alex disabled the chat throttle! Hi", "<alex> "),
        ("The Guild has reached Level 12! Hooray!", ""),
        ("GUILD QUEST TIER II COMPLETED!", ""),
    ];
    for (text, place) in cases {
        let heads = [(STEVE.as_str(), 77), (ALEX.as_str(), 78)];
        let (mut core, now) = heads_core(knows(&["steve", "alex"]), &heads);
        let sent = match text.contains("throttle") {
            true => format!("Guild > {text}"),
            false => text.into(),
        };
        let mut actions = core.handle(line(&sent), now);
        if text.starts_with("The old") {
            actions.extend(core.handle(no_player("the"), now));
        }
        let expected = with_heads(&format!("{place}**{text}**"), &["steve", "alex"]);
        assert_eq!(shown(&actions), [expected], "{text}");
    }
}

#[test]
fn a_kick_gets_one_edit_once_neither_head_is_on_the_way() {
    let kicked = "[VIP] Steve was kicked from the guild by [MVP+] Alex!";
    let (mut core, now) = heads_core(knows(&["steve", "alex"]), &[]);
    let posts = core.handle(line(kicked), now);
    assert_eq!(uploads(&posts), [STEVE, ALEX]);
    assert_eq!(
        shown(&posts),
        [
            "<:blank:950>\u{2002}**[VIP] Steve** was kicked from the guild by <:blank:950> [MVP+] Alex!"
        ]
    );
    core.handle(posted(&posts, Some(message(601))), now);
    assert_eq!(edits(&core.handle(uploaded(STEVE, Some(77)), now)), []);
    let both = with_heads(
        "<steve> **[VIP] Steve** was kicked from the guild by <alex> [MVP+] Alex!",
        &["steve", "alex"],
    );
    assert_eq!(
        edits(&core.handle(uploaded(ALEX, Some(78)), now)),
        [(601, both.as_str())]
    );
}
