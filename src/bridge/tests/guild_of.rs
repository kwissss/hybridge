// !guildof shows which guild a player is in, for any player on Hypixel.
use super::guild_key_refusals::{ELSEWHERE, INVALID, OUTSIDE, bridge_page, refused};
use super::guild_keys::{
    APPLICATION, GUILD, ONLY_MEMBERS, keys, listed_with_old_names, sent, steve_in_the_guild,
    top_week,
};
use super::live_answers::{from_both, told};
use super::lookups::{MOJANG_POLARBLUNK, answered, answers, prefix_from, uuid};
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, fetches};
use super::player_links::directory_knows;
use super::rejected_keys::API_KEY_REFUSED;
use super::request_causes::{lines, member};
use super::*;

pub(super) const NO_GUILD: &str = r#"{"success":true,"guild":null}"#;
const NO_KEY: &str = "Lookups need a Hypixel key. The person who hosts the bridge can set one.";
const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";
const POLARBLUNKS: Fetch = Fetch::GuildOf(POLARBLUNK);
// A settled core is 3 days and 4 hours after it.
const JOINED: &str = r#""joined":1699726403000"#;

// A guild with this many members. The given one is the last of them.
pub(super) fn guild(name: &str, members: usize, last: &str) -> String {
    let others: String = (1..members)
        .map(|other| format!(r#"{{"uuid":"{other:032x}","rank":"Member","joined":1}},"#))
        .collect();
    let name = serde_json::to_string(name).unwrap();
    format!(r#"{{"success":true,"guild":{{"name":{name},"members":[{others}{last}]}}}}"#)
}

fn polarblunk(rest: &str) -> String {
    format!(r#"{{"uuid":"{POLARBLUNK}"{rest}}}"#)
}

fn mining_cult() -> String {
    let member = polarblunk(&format!(r#","rank":"Officer",{JOINED}"#));
    guild("Mining Cult", 118, &member)
}

const IN_MINING_CULT: &str =
    "PolarBlunk is in Mining Cult as Officer, 118 members, joined 3d 4h ago";

fn asks(user: u64) -> Event {
    prefix_from(user, "!guildof PolarBlunk")
}

// The line in the game and the text in the bridge channel.
fn shown((mut core, now): (Core, Instant), question: Event, body: &str) -> (String, String) {
    let mut actions = core.handle(question, now);
    actions.extend(core.handle(fetched(POLARBLUNKS, body), now));
    told(shown_over_time(&mut core, actions, now))
}

#[test]
fn each_answer_shows_in_the_game_and_in_the_bridge_channel() {
    let in_guild = |rest: &str| guild("Mining Cult", 118, &polarblunk(rest));
    for (label, body, game, bridge) in [
        (
            "in a guild",
            mining_cult(),
            IN_MINING_CULT,
            "**PolarBlunk** is in **Mining Cult** as Officer, 118 members, joined <t:1699726403:R>",
        ),
        (
            "in no guild",
            NO_GUILD.into(),
            "PolarBlunk is in no guild.",
            "PolarBlunk is in no guild.",
        ),
        (
            "without a rank",
            in_guild(&format!(",{JOINED}")),
            "PolarBlunk is in Mining Cult, 118 members, joined 3d 4h ago",
            "**PolarBlunk** is in **Mining Cult**, 118 members, joined <t:1699726403:R>",
        ),
        (
            "without a join date",
            in_guild(r#","rank":"Officer""#),
            "PolarBlunk is in Mining Cult as Officer, 118 members",
            "**PolarBlunk** is in **Mining Cult** as Officer, 118 members",
        ),
        (
            "missing from the members",
            guild("Mining Cult", 1, r#"{"uuid":"0"}"#),
            "PolarBlunk is in Mining Cult, 1 member",
            "**PolarBlunk** is in **Mining Cult**, 1 member",
        ),
    ] {
        for question in from_both("!guildof PolarBlunk") {
            let (line, post) = shown(steve_in_the_guild(settings()), question, &body);
            assert_eq!(line, format!("gc {game}"), "{label}");
            assert_eq!(post, bridge, "{label}");
        }
    }
}

#[test]
fn a_question_without_a_player_says_how_to_name_one() {
    for (prefix, expected) in [
        ("!", "Name a player, for example !guildof PolarBlunk."),
        ("?", "Name a player, for example ?guildof PolarBlunk."),
    ] {
        for question in from_both(&format!("{prefix}guildof")) {
            let start = settings().with_command_prefix(prefix.into());
            let (mut core, now) = steve_in_the_guild(start);
            let actions = core.handle(question, now);
            assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
            assert_eq!(answers(&mut core, actions, now), [gc(expected)]);
        }
    }
}

// The bridge knows its own guild from the game, so this works without a key too.
#[test]
fn a_member_of_the_guild_of_the_bridge_causes_no_request() {
    let joined = JoinDate {
        uuid: STEVE,
        joined: wall(0) - Duration::from_secs(86_400),
        celebrated: None,
    };
    for (application, guild_key) in [(true, true), (true, false), (false, true), (false, false)] {
        for (dates, line, post) in [
            (
                vec![joined.clone()],
                "Steve is in Quiet Harbor Lanterns as Member, 2 members, joined 1d ago",
                "**Steve** is in **Quiet Harbor Lanterns** as Member, 2 members, joined <t:1699913600:R>",
            ),
            (
                vec![],
                "Steve is in Quiet Harbor Lanterns as Member, 2 members",
                "**Steve** is in **Quiet Harbor Lanterns** as Member, 2 members",
            ),
        ] {
            let kept = Kept {
                join_dates: dates,
                ..ranked_kept()
            };
            let (mut core, now) = ranked_core_with((keys(application, guild_key), kept));
            let actions = core.handle(prefix_from(7, "!guildof Steve"), now);
            assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
            let shown = told(shown_over_time(&mut core, actions, now));
            assert_eq!(shown, (format!("gc {line}"), post.into()));
        }
    }
}

#[test]
fn a_player_who_joins_or_leaves_the_guild_of_the_bridge_changes_the_answer() {
    let (mut core, now) = steve_in_the_guild(settings());
    core.handle(asks(7), now);
    core.handle(fetched(POLARBLUNKS, NO_GUILD), now);
    let at = |second| now + Duration::from_secs(second);
    core.handle(line("[VIP] PolarBlunk joined the guild!"), at(10));
    let actions = core.handle(asks(8), at(10));
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    let sent = answers(&mut core, actions, at(10));
    let joined = "PolarBlunk is in Quiet Harbor Lanterns, 3 members, joined 0s ago";
    assert_eq!(sent.last(), Some(&gc(joined)));
    core.handle(line("[VIP] Steve left the guild!"), at(20));
    let actions = core.handle(prefix_from(9, "!guildof Steve"), at(20));
    assert_eq!(fetches(&actions), [&Fetch::GuildOf(STEVE)]);
}

#[test]
fn a_member_of_the_guild_that_the_bridge_account_left_is_asked_about() {
    let (mut core, now) = steve_in_the_guild(settings());
    core.handle(line(super::account_leaves::KICKED), now);
    let actions = core.handle(prefix_from(7, "!guildof Steve"), now);
    assert_eq!(fetches(&actions), [&Fetch::GuildOf(STEVE)]);
}

#[test]
fn each_key_reads_the_guild_of_a_player_outside_the_guild_as_other_lookups_do() {
    for (application, guild_key, text) in [
        (true, true, IN_MINING_CULT),
        (true, false, IN_MINING_CULT),
        (false, true, ONLY_MEMBERS),
        (false, false, NO_KEY),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(application, guild_key));
        let mut actions = core.handle(asks(7), now);
        let expected = (application.then_some((POLARBLUNKS, APPLICATION))).into_iter();
        assert_eq!(sent(&actions), expected.collect::<Vec<_>>());
        if application {
            actions.extend(core.handle(fetched(POLARBLUNKS, &mining_cult()), now));
        }
        assert_eq!(answers(&mut core, actions, now), [gc(text)]);
    }
}

// No member list came yet, so the bridge asks with the Guild key first.
#[test]
fn a_player_refused_as_outside_the_guild_is_asked_with_the_application_key() {
    let kept = Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((keys(true, true), kept));
    assert_eq!(sent(&core.handle(asks(7), now)), [(POLARBLUNKS, GUILD)]);
    let again = core.handle(refused(POLARBLUNKS, OUTSIDE), now);
    assert_eq!(sent(&again), [(POLARBLUNKS, APPLICATION)]);
    let alerts = again.iter().filter(|a| matches!(a, Action::Alert { .. }));
    assert_eq!(alerts.count(), 0);
}

#[test]
fn an_answer_counts_for_15_minutes_and_says_how_old_it_is() {
    let post =
        "**PolarBlunk** is in **Mining Cult** as Officer, 118 members, joined <t:1699726403:R>";
    let old = "\n-# Updated <t:1700000003:R>.";
    for (second, age) in [(60, ""), (15 * 60 - 1, old)] {
        let (mut core, now) = steve_in_the_guild(settings());
        core.handle(asks(7), now);
        core.handle(fetched(POLARBLUNKS, &mining_cult()), now);
        let later = now + Duration::from_secs(second);
        let actions = core.handle(asks(8), later);
        assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
        let (_, shown) = told(shown_over_time(&mut core, actions, later));
        assert_eq!(shown, format!("{post}{age}"));
        let end = now + Duration::from_secs(15 * 60);
        assert_eq!(fetches(&core.handle(asks(9), end)), [&POLARBLUNKS]);
    }
}

#[test]
fn a_failed_answer_counts_for_a_minute() {
    for (label, answer, text) in [
        ("an outage", answered(POLARBLUNKS, 502, ""), UNAVAILABLE),
        (
            "a refused key",
            refused(POLARBLUNKS, INVALID),
            API_KEY_REFUSED,
        ),
        (
            "a failure with status 200",
            fetched(POLARBLUNKS, r#"{"success":false,"guild":null}"#),
            UNAVAILABLE,
        ),
        (
            "an answer without the guild",
            fetched(POLARBLUNKS, r#"{"success":true}"#),
            UNAVAILABLE,
        ),
        (
            "a guild without a name",
            fetched(POLARBLUNKS, r#"{"success":true,"guild":{"members":[]}}"#),
            UNAVAILABLE,
        ),
        (
            "a guild without members",
            fetched(POLARBLUNKS, r#"{"success":true,"guild":{"name":"A"}}"#),
            UNAVAILABLE,
        ),
    ] {
        let (mut core, now) = steve_in_the_guild(settings());
        let mut actions = core.handle(asks(7), now);
        actions.extend(core.handle(answer, now));
        assert_eq!(answers(&mut core, actions, now), [gc(text)], "{label}");
        let at = |second| now + Duration::from_secs(second);
        let actions = core.handle(asks(8), at(59));
        assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{label}");
        assert_eq!(answers(&mut core, actions, at(59)), [gc(text)], "{label}");
        if text == UNAVAILABLE {
            let actions = core.handle(asks(9), at(60));
            assert_eq!(fetches(&actions), [&POLARBLUNKS], "{label}");
        }
    }
}

#[test]
fn a_question_during_another_one_shares_its_request() {
    let (mut core, now) = steve_in_the_guild(settings());
    let mut actions = core.handle(asks(7), now);
    assert_eq!(
        lines(&actions),
        [("guild_of", APPLICATION, "guildof", member(7))]
    );
    actions.extend(core.handle(asks(8), now));
    actions.extend(core.handle(fetched(POLARBLUNKS, NO_GUILD), now));
    assert_eq!(fetches(&actions), [&POLARBLUNKS]);
    let none = || gc("PolarBlunk is in no guild.");
    assert_eq!(answers(&mut core, actions, now), [none(), none()]);
}

#[test]
fn an_answer_about_another_guild_changes_nothing_of_the_guild_of_the_bridge() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    core.handle(top_week(), now);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), now);
    let guild_key = "Guild key: **working**";
    assert!(bridge_page(&mut core, now).contains(guild_key));
    core.handle(asks(7), now);
    let answered = core.handle(fetched(POLARBLUNKS, &mining_cult()), now);
    let saves = answered.iter().filter(|a| matches!(a, Action::Save(_)));
    assert_eq!(saves.count(), 0, "{answered:?}");
    assert!(bridge_page(&mut core, now).contains(guild_key));
    let later = now + Duration::from_secs(30);
    assert_eq!(sent(&core.handle(top_week(), later)), []);
    let steve = core.handle(prefix_from(8, "!guildof Steve"), later);
    let shown = answers(&mut core, steve, later);
    let own = "Steve is in Quiet Harbor Lanterns as Member, 2 members, joined 33s ago";
    assert_eq!(shown.last(), Some(&gc(own)));
}

// The list shows a name that Mojang has not answered, so PolarBlunk may be a member.
#[test]
fn a_guild_key_of_another_guild_stays_so_after_an_answer_about_a_player() {
    let (mut core, now) = listed_with_old_names();
    core.handle(top_week(), now);
    core.handle(refused(Fetch::Guild(BRIDGE_ACCOUNT), OUTSIDE), now);
    core.handle(asks(7), now);
    let named = fetched(uuid("polarblunk"), MOJANG_POLARBLUNK);
    let actions = core.handle(named, now);
    assert_eq!(sent(&actions), [(POLARBLUNKS, GUILD)]);
    core.handle(fetched(POLARBLUNKS, &mining_cult()), now);
    let page = bridge_page(&mut core, now);
    assert!(page.contains(ELSEWHERE), "{page}");
}

#[test]
fn a_guild_name_and_a_rank_cannot_do_more_than_other_text() {
    for (name, rank, game, bridge) in [
        (
            "Badword Club",
            "Officer",
            "PolarBlunk is in [censored] Club as Officer, 1 member",
            "PolarBlunk is in [censored] Club as Officer, 1 member",
        ),
        (
            "@everyone",
            "<@7>",
            "PolarBlunk is in @everyone as <@7>, 1 member",
            "**PolarBlunk** is in **\\@everyone** as \\<\\@7>, 1 member",
        ),
        (
            "Two\n# Lines",
            "Big\r\n-# Boss",
            "PolarBlunk is in Two # Lines as Big -# Boss, 1 member",
            "**PolarBlunk** is in **Two # Lines** as Big -# Boss, 1 member",
        ),
        (
            "https://example.com",
            "Officer",
            "PolarBlunk is in as Officer, 1 member [LINK](bõъфs#юÌãá5GćáU]Aяжzs&CJQ[+9vщἱ)",
            "**PolarBlunk** is in **https://example.com** as Officer, 1 member",
        ),
    ] {
        let rank = serde_json::to_string(rank).unwrap();
        let body = guild(name, 1, &polarblunk(&format!(r#","rank":{rank}"#)));
        for question in from_both("!guildof PolarBlunk") {
            let start = settings().with_filtered_words(vec!["badword".into()]);
            let (line, post) = shown(steve_in_the_guild(start), question, &body);
            assert_eq!(line, format!("gc {game}"));
            assert_eq!(post, bridge);
        }
    }
}
