// Which of the two Hypixel keys reads what, and how each one waits for its own rate limit.
use super::auto_ranks::profile;
use super::lookups::{prefix_from, profiles, uuid};
use super::members_page::{BRIDGE_ACCOUNT, feed, list_of, listed};
use super::player_links::directory_knows;
use super::*;

pub(super) const APPLICATION: HypixelKey = HypixelKey::Application;
pub(super) const GUILD: HypixelKey = HypixelKey::Guild;
pub(super) const ONLY_MEMBERS: &str = "The bridge's Guild key reads only guild members. The person who hosts the bridge can set an API key too.";

pub(super) fn keys(application: bool, guild: bool) -> Settings {
    settings().with_lookups(application).with_guild_key(guild)
}

// The requests that carry a key, each with its key.
pub(super) fn sent(actions: &[Action]) -> Vec<(Fetch, HypixelKey)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Fetch(fetch) => Some((fetch.clone(), APPLICATION)),
            Action::FetchWithGuildKey(fetch) => Some((fetch.clone(), GUILD)),
            _ => None,
        })
        .filter(|(fetch, _)| fetch.source() == crate::bridge::Source::Hypixel)
        .collect()
}

// The member list shows Steve, and PolarBlunk is outside the guild.
pub(super) fn steve_in_the_guild(settings: Settings) -> (Core, Instant) {
    let mut kept = ranked_kept();
    kept.player_names.extend(directory_knows(&["PolarBlunk"]));
    ranked_core_with((settings, kept))
}

pub(super) fn top_week() -> Event {
    let mut event = slash("top", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec!["week".into()];
    }
    event
}

#[test]
fn each_key_reads_what_it_may() {
    let both = (true, true);
    let only_guild = (false, true);
    let only_application = (true, false);
    let guild = || (top_week(), Fetch::Guild(BRIDGE_ACCOUNT));
    let member = || (prefix_from(1, "!level Steve"), profiles(STEVE));
    let outside = || (prefix_from(1, "!level PolarBlunk"), profiles(POLARBLUNK));
    for ((application, guild_key), asks, key) in [
        (both, guild(), Some(GUILD)),
        (both, member(), Some(GUILD)),
        (both, outside(), Some(APPLICATION)),
        (only_guild, guild(), Some(GUILD)),
        (only_guild, member(), Some(GUILD)),
        (only_guild, outside(), None),
        (only_application, guild(), Some(APPLICATION)),
        (only_application, member(), Some(APPLICATION)),
        (only_application, outside(), Some(APPLICATION)),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(application, guild_key));
        let (question, fetch) = asks;
        let actions = core.handle(question, now);
        let expected: Vec<_> = key.map(|key| (fetch, key)).into_iter().collect();
        assert_eq!(sent(&actions), expected, "{application} {guild_key}");
        if key.is_none() {
            assert_eq!(
                super::lookups::answers(&mut core, actions, now),
                [gc(ONLY_MEMBERS)]
            );
        }
    }
}

#[test]
fn a_player_who_may_be_a_member_is_read_with_the_guild_key() {
    // No member list came yet.
    let kept = Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((keys(true, true), kept));
    let actions = core.handle(prefix_from(1, "!level PolarBlunk"), now);
    assert_eq!(sent(&actions), [(profiles(POLARBLUNK), GUILD)]);
}

// The list shows two names that Mojang has not answered, one of them an old name of Steve.
pub(super) fn listed_with_old_names() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(keys(true, true));
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Member --"),
        listed("OldSteve ●  Another ●  ", &[true, true]),
    ]);
    feed(&mut core, list, now);
    (core, now + Duration::from_secs(5))
}

fn mojang_names_steve() -> Event {
    fetched(uuid("steve"), player_links::MOJANG_STEVE)
}

#[test]
fn a_renamed_member_is_read_with_the_guild_key_under_the_new_name() {
    let (mut core, now) = listed_with_old_names();
    core.handle(prefix_from(1, "!level Steve"), now);
    let actions = core.handle(mojang_names_steve(), now);
    assert_eq!(sent(&actions), [(profiles(STEVE), GUILD)]);
}

#[test]
fn a_member_who_left_is_read_with_the_application_key_also_while_a_listed_name_is_unknown() {
    let (mut core, now) = listed_with_old_names();
    core.handle(line("[VIP] Steve left the guild!"), now);
    core.handle(mojang_names_steve(), now);
    let actions = core.handle(prefix_from(1, "!level Steve"), now);
    assert_eq!(sent(&actions), [(profiles(STEVE), APPLICATION)]);
}

#[test]
fn the_museum_is_read_with_the_key_of_its_player() {
    let museum = Fetch::Museum(ProfileId::parse("22222222-2222-2222-2222-222222222222").unwrap());
    for (player, uuid, key) in [
        ("Steve", STEVE, GUILD),
        ("PolarBlunk", POLARBLUNK, APPLICATION),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        let asked = core.handle(prefix_from(1, &format!("!nw {player}")), now);
        assert_eq!(sent(&asked), [(profiles(uuid), key)]);
        let body = profile(uuid, 20_000)
            .replace(
                r#""cute_name""#,
                r#""profile_id":"22222222-2222-2222-2222-222222222222","cute_name""#,
            )
            .replace(
                r#""leveling""#,
                r#""inventory":{"inv_contents":{"type":0,"data":"H4sI"}},"leveling""#,
            );
        let mut actions = core.handle(fetched(profiles(uuid), &body), now);
        for list in [Fetch::NetworthPrices, Fetch::NetworthItems] {
            actions.extend(core.handle(fetched(list, ""), now));
        }
        assert_eq!(sent(&actions), [(museum.clone(), key)], "{player}");
    }
}

#[test]
fn a_question_joins_the_fetch_that_is_on_its_way_and_a_kept_answer_counts_for_both_keys() {
    let (mut core, now) = steve_in_the_guild(keys(false, true));
    let mut asked = core.handle(prefix_from(1, "!level Steve"), now);
    assert_eq!(sent(&asked), [(profiles(STEVE), GUILD)]);
    let left = [line("[VIP] Steve left the guild!")];
    feed(&mut core, left.into(), now);
    // Steve is outside the guild now, which the Guild key does not read.
    let joined = core.handle(prefix_from(2, "!level Steve"), now);
    assert_eq!(sent(&joined), []);
    asked.extend(joined);
    asked.extend(core.handle(fetched(profiles(STEVE), &profile(STEVE, 20_000)), now));
    let level = "SkyBlock level for Steve (Apple): 200 | Total XP: 20,000 | XP for level 201: 100";
    let shown = super::lookups::answers(&mut core, asked, now);
    assert_eq!(shown, [gc(level), gc(level)]);
    let later = now + Duration::from_secs(60);
    let kept = core.handle(prefix_from(3, "!level Steve"), later);
    assert_eq!(sent(&kept), []);
    assert_eq!(super::lookups::answers(&mut core, kept, later), [gc(level)]);
}

#[test]
fn a_paused_key_does_not_hold_up_the_other_and_a_throttled_request_keeps_its_key() {
    let member = ("Steve", STEVE, GUILD);
    let outside = ("PolarBlunk", POLARBLUNK, APPLICATION);
    for (paused, other) in [(member, outside), (outside, member)] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        let (player, uuid, key) = paused;
        let asked = core.handle(prefix_from(1, &format!("!level {player}")), now);
        assert_eq!(sent(&asked), [(profiles(uuid), key)]);
        let limit = RateLimit {
            remaining: 0,
            reset: Duration::from_secs(20),
        };
        let throttled = fetched_with_limit(profiles(uuid), 429, "{}", Some(limit));
        assert_eq!(sent(&core.handle(throttled, now)), [], "{player}");
        let (player, other_uuid, other_key) = other;
        let asked = core.handle(prefix_from(2, &format!("!level {player}")), now);
        assert_eq!(sent(&asked), [(profiles(other_uuid), other_key)]);
        let early = core.handle(Event::Tick, now + Duration::from_secs(19));
        assert_eq!(sent(&early), []);
        let reset = core.handle(Event::Tick, now + Duration::from_secs(20));
        assert_eq!(sent(&reset), [(profiles(uuid), key)]);
    }
}

// Each key counts only the requests that it has on the way.
#[test]
fn the_answers_of_one_key_do_not_count_against_the_limit_of_the_other() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    core.handle(prefix_from(1, "!level PolarBlunk"), now);
    core.handle(prefix_from(2, "!level Steve"), now);
    let one_left = RateLimit {
        remaining: 1,
        reset: Duration::from_secs(200),
    };
    let steve = profile(STEVE, 20_000);
    let answered = fetched_with_limit(profiles(STEVE), 200, &steve, Some(one_left));
    core.handle(answered, now);
    let asked = core.handle(top_week(), now);
    assert_eq!(sent(&asked), [(Fetch::Guild(BRIDGE_ACCOUNT), GUILD)]);
}
