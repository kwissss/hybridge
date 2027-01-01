// For 5 minutes, the bridge remembers that Hypixel refused a player with the Guild key as outside
// the guild.
use super::accounts::link_slash;
use super::failed_reads::{guild_from_level_200, level_fails};
use super::guild_key_refusals::{INVALID, OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, ONLY_MEMBERS, keys, sent, steve_in_the_guild};
use super::join_reads::{World, known};
use super::join_requests::{JOINED, REQUEST};
use super::link_members::guild_list;
use super::lookups::{answers, prefix_from, profiles, uuid};
use super::members_page::feed;
use super::next_rank_promotions::failed;
use super::player_links::{MOJANG_STEVE, directory_knows, link};
use super::rejected_keys::API_KEY_REFUSED;
use super::waitlist_level::pressed;
use super::*;

// No member list came yet, so each player may be a member.
fn before_the_first_list(application: bool) -> (Core, Instant) {
    let kept = Kept {
        player_names: directory_knows(&["Steve", "PolarBlunk"]),
        ..Kept::default()
    };
    ready_core_with((keys(application, true), kept))
}

fn after(start: Instant, second: u64) -> Instant {
    start + Duration::from_secs(second)
}

fn outside(fetch: &Fetch) -> Event {
    refused(fetch.clone(), OUTSIDE)
}

// Another member asks each time, because each has a cooldown of their own. Hypixel refuses the
// player with each key. Gives the requests and the answer.
fn asks(
    core: &mut Core,
    start: Instant,
    second: u64,
    command: &str,
) -> (Vec<(Fetch, HypixelKey)>, Vec<Action>) {
    let now = after(start, second);
    let mut actions = core.handle(prefix_from(second + 1, command), now);
    let requests = sent(&actions);
    for (fetch, _) in &requests {
        actions.extend(core.handle(outside(fetch), now));
    }
    (requests, answers(core, actions, now))
}

// The bridge loses Hypixel at this second and reads the list again within 10 seconds of its return.
fn returns_to_a_list(core: &mut Core, start: Instant, second: u64, players: &[&str]) {
    core.handle(Event::Disconnected(Side::Minecraft), after(start, second));
    core.handle(Event::Connected(Side::Minecraft), after(start, second));
    core.handle(account_login("TIDEWATERRRRRRRR"), after(start, second));
    let asked = (1..=10).map(|wait| after(start, second + wait)).find(|at| {
        let ticked = core.handle(Event::Tick, *at);
        sends(ticked).contains(&Action::SendInGame("g members".into()))
    });
    let asked = asked.expect("control: the bridge reads the list");
    feed(core, guild_list(players), asked);
}

#[test]
fn a_player_refused_as_outside_the_guild_is_not_asked_about_for_5_minutes() {
    let player = Fetch::Player(POLARBLUNK);
    for (command, read) in [
        ("!commissions PolarBlunk", player.clone()),
        ("!nucleus PolarBlunk", player),
        ("!level PolarBlunk", profiles(POLARBLUNK)),
    ] {
        let (mut core, now) = before_the_first_list(false);
        for (second, sends) in [(0, true), (1, false), (299, false), (300, true)] {
            let (requests, shown) = asks(&mut core, now, second, command);
            let expected: Vec<_> = sends.then(|| (read.clone(), GUILD)).into_iter().collect();
            assert_eq!(requests, expected, "{command}, second {second}");
            assert_eq!(shown, [gc(ONLY_MEMBERS)], "{command}, second {second}");
        }
    }
}

#[test]
fn all_commands_share_the_refusal_of_a_player_and_other_players_are_asked_about() {
    let (mut core, now) = before_the_first_list(false);
    asks(&mut core, now, 0, "!level PolarBlunk");
    let (requests, shown) = asks(&mut core, now, 1, "!nucleus PolarBlunk");
    assert_eq!((requests, shown), (vec![], vec![gc(ONLY_MEMBERS)]));
    let (requests, _) = asks(&mut core, now, 2, "!level Steve");
    assert_eq!(requests, [(profiles(STEVE), GUILD)]);
}

#[test]
fn a_rejected_api_key_counts_as_none_only_during_its_pause() {
    let (mut core, now) = before_the_first_list(true);
    let command = "!level PolarBlunk";
    let read = profiles(POLARBLUNK);
    core.handle(prefix_from(1, command), now);
    core.handle(outside(&read), now);
    let rejected = core.handle(refused(read.clone(), INVALID), now);
    assert_eq!(answers(&mut core, rejected, now), [gc(API_KEY_REFUSED)]);
    let (requests, shown) = asks(&mut core, now, 10, command);
    assert_eq!((requests, shown), (vec![], vec![gc(ONLY_MEMBERS)]));
    // At second 310, the refusal of Steve still counts, and the API key may work again.
    let (requests, _) = asks(&mut core, now, 20, "!level Steve");
    assert_eq!(requests, [(profiles(STEVE), GUILD)]);
    core.handle(prefix_from(400, "!level Steve"), after(now, 310));
    let moved = core.handle(outside(&profiles(STEVE)), after(now, 310));
    assert_eq!(sent(&moved), [(profiles(STEVE), APPLICATION)]);
}

#[test]
fn with_a_working_api_key_a_refused_player_is_asked_about_again() {
    let command = "!level PolarBlunk";
    let read = profiles(POLARBLUNK);
    let both = [(read.clone(), GUILD), (read.clone(), APPLICATION)];
    let (mut core, now) = before_the_first_list(true);
    for second in [0, 60] {
        core.handle(prefix_from(second + 1, command), after(now, second));
        let mut requests = vec![(read.clone(), GUILD)];
        requests.extend(sent(&core.handle(outside(&read), after(now, second))));
        assert_eq!(requests, both, "second {second}");
        core.handle(failed(&read), after(now, second));
    }
}

#[test]
fn a_player_who_joins_within_the_5_minutes_is_asked_about_again() {
    let (mut core, now) = before_the_first_list(false);
    asks(&mut core, now, 0, "!level Steve");
    core.handle(line(JOINED), after(now, 1));
    let (requests, _) = asks(&mut core, now, 2, "!level Steve");
    assert_eq!(requests, [(profiles(STEVE), GUILD)]);
}

#[test]
fn a_player_who_joins_before_mojang_names_them_is_asked_about_again() {
    let kept = Kept {
        links: vec![link(7, "Steve")],
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with((keys(false, true), kept));
    core.handle(prefix_from(7, "!level"), now);
    core.handle(outside(&profiles(STEVE)), now);
    core.handle(line(JOINED), after(now, 1));
    core.handle(failed(&uuid("steve")), after(now, 1));
    core.handle(prefix_from(8, "!level Steve"), after(now, 100));
    let named = core.handle(fetched(uuid("steve"), MOJANG_STEVE), after(now, 100));
    assert_eq!(sent(&named), [(profiles(STEVE), GUILD)]);
}

// Hypixel does not know the new member yet. The bridge's own read at the join gets the first
// refusal, and a full member list comes while Hypixel still refuses them.
#[test]
fn a_refusal_in_the_minute_after_a_join_does_not_count() {
    let mut world = World::new((keys(false, true).with_auto_link(true), known()));
    let now = world.now;
    let steve = vec![(Fetch::Player(STEVE), GUILD)];
    assert_eq!(sent(&world.joins("Steve")), steve);
    world.handle(outside(&Fetch::Player(STEVE)));
    for (second, sends) in [
        (1, true),
        (30, true),
        (59, true),
        (60, true),
        (61, false),
        (359, false),
        (360, true),
    ] {
        if second == 30 {
            returns_to_a_list(&mut world.core, now, 20, &["Quill", "Steve"]);
        }
        let (requests, _) = asks(&mut world.core, now, second, "!level Steve");
        let expected: Vec<_> = (sends.then(|| (profiles(STEVE), GUILD)))
            .into_iter()
            .collect();
        assert_eq!(requests, expected, "second {second}");
    }
}

#[test]
fn a_refusal_of_a_request_from_before_the_join_does_not_count() {
    let (mut core, now) = before_the_first_list(false);
    core.handle(prefix_from(1, "!level Steve"), now);
    core.handle(line(JOINED), after(now, 1));
    core.handle(outside(&profiles(STEVE)), after(now, 2));
    let (requests, _) = asks(&mut core, now, 3, "!level Steve");
    assert_eq!(requests, [(profiles(STEVE), GUILD)]);
}

#[test]
fn a_player_whose_join_the_bridge_missed_is_asked_about_again() {
    type Shows = fn(&mut Core, Instant);
    let shows: [(&str, Shows); 2] = [
        ("list", |core, now| {
            returns_to_a_list(core, now, 2, &["PolarBlunk", "Steve"]);
        }),
        ("rank change", |core, now| {
            let promoted = line("[VIP] Steve was promoted from Member to Officer");
            core.handle(promoted, after(now, 2));
        }),
    ];
    for (label, shows) in shows {
        let (mut core, now) = before_the_first_list(false);
        asks(&mut core, now, 0, "!level Steve");
        feed(&mut core, guild_list(&["PolarBlunk"]), after(now, 1));
        shows(&mut core, now);
        let (requests, _) = asks(&mut core, now, 12, "!level Steve");
        assert_eq!(requests, [(profiles(STEVE), GUILD)], "{label}");
    }
}

// The Guild key is of another guild, so Hypixel refuses every member.
#[test]
fn a_new_list_does_not_end_the_refusal_of_a_member_whom_the_last_one_showed() {
    let (mut core, now) = before_the_first_list(false);
    feed(&mut core, guild_list(&["Steve"]), now);
    // Without their answers, these reads of the login would take the lines of the next list.
    all_permissions(&mut core, now);
    guild_info_answered(&mut core, now);
    let (requests, _) = asks(&mut core, now, 100, "!level Steve");
    assert_eq!(requests, [(profiles(STEVE), GUILD)]);
    returns_to_a_list(&mut core, now, 101, &["Steve"]);
    let (requests, _) = asks(&mut core, now, 111, "!level Steve");
    assert_eq!(requests, []);
}

#[test]
fn a_join_request_and_a_press_on_join_ask_within_the_5_minutes() {
    let (mut core, now) = guild_from_level_200(false, true);
    asks(&mut core, now, 0, "!level Steve");
    let requested = core.handle(line(REQUEST), after(now, 10));
    assert_eq!(sent(&requested), [(profiles(STEVE), GUILD)]);

    let (mut core, now) = guild_from_level_200(true, true);
    core.handle(prefix_from(1, "!level Steve"), now);
    core.handle(outside(&profiles(STEVE)), now);
    core.handle(refused(profiles(STEVE), INVALID), now);
    let pressed = core.handle(pressed(8, "b1"), after(now, 10));
    assert_eq!(sent(&pressed), [(profiles(STEVE), GUILD)]);
}

#[test]
fn a_refusal_says_more_than_the_failed_read_before_it() {
    let (mut core, now) = guild_from_level_200(false, true);
    level_fails(&mut core, "Steve", now);
    core.handle(line(REQUEST), after(now, 1));
    core.handle(outside(&profiles(STEVE)), after(now, 1));
    let (requests, shown) = asks(&mut core, now, 2, "!level Steve");
    assert_eq!((requests, shown), (vec![], vec![gc(ONLY_MEMBERS)]));
}

// Without the refusal, this link would read the profile again.
#[test]
fn a_link_takes_the_kept_profile_of_a_refused_player() {
    let (mut core, now) = steve_in_the_guild(keys(false, true));
    let player = Fetch::Player(STEVE);
    let names_bob = r#"{"success":true,"player":{"socialMedia":{"links":{"DISCORD":"bob"}}}}"#;
    core.handle(link_slash(7, "t1", &["Steve"]), now);
    core.handle(fetched(player, names_bob), now);
    asks(&mut core, now, 290, "!level Steve");
    let linked = core.handle(link_slash(7, "t2", &["Steve"]), after(now, 300));
    assert_eq!(sent(&linked), []);
    let text = format!("{linked:?}");
    assert!(text.contains("names another Discord account"), "{text}");
}
