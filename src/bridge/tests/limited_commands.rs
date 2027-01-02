// Each command that reads the Hypixel API, while a limit of Hypixel holds the read back.
use super::auto_rank_runs::logged_in;
use super::auto_ranks::{profile, rule};
use super::failed_reads::{
    APPLE_ID, UNAVAILABLE, guild_from_level_200, no_answer, polarblunk_has_apple,
};
use super::guild_by_name::stone_masons;
use super::guild_keys::{sent, top_week};
use super::join_requests::REQUEST;
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::{BRIDGE_ACCOUNT, fetches, officer_opens};
use super::next_rank_promotions::{answered, check};
use super::next_ranks::{asked, member_start, start};
use super::player_directory::guild_with;
use super::player_links::directory_knows;
use super::request_limits::{limited, throttled};
use super::seen::OFFLINE;
use super::waitlist_level::{TRY_AGAIN, deferred, level_200, pressed, replaced};
use super::*;

const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const STATUS: Fetch = Fetch::OnlineStatus(POLARBLUNK);
const GUILD: Fetch = Fetch::Guild(BRIDGE_ACCOUNT);

fn knows_polarblunk() -> (Core, Instant) {
    settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    })
}

// Hypixel limits the bridge at this read, and answers each one before it.
fn limited_at(read: &Fetch) -> impl Fn(&Fetch) -> Event {
    move |fetch| match fetch {
        fetch if fetch == read => throttled(fetch.clone(), 240),
        Fetch::OnlineStatus(_) => fetched(fetch.clone(), OFFLINE),
        _ => fetched(fetch.clone(), &polarblunk_has_apple()),
    }
}

#[test]
fn each_command_names_the_limit_at_once_and_reads_again_after_it() {
    let apple = ProfileId::parse(APPLE_ID).unwrap();
    for (command, read) in [
        ("!level PolarBlunk", profiles(POLARBLUNK)),
        ("!networth PolarBlunk", profiles(POLARBLUNK)),
        ("!commissions PolarBlunk", PLAYER),
        ("!nucleus PolarBlunk", PLAYER),
        ("!museum PolarBlunk", Fetch::Museum(apple)),
        ("!garden PolarBlunk", Fetch::Garden(apple)),
        ("!seen PolarBlunk", STATUS),
        ("!seen PolarBlunk", PLAYER),
        ("!guildof PolarBlunk", Fetch::GuildOf(POLARBLUNK)),
        ("!guild stone masons", stone_masons()),
    ] {
        let (mut core, now) = knows_polarblunk();
        let at = |seconds| now + Duration::from_secs(seconds);
        let row = format!("{command}, {read:?}");
        let actions = check(&mut core, prefix_from(1, command), &limited_at(&read), now);
        assert!(fetches(&actions).contains(&&read), "{row}");
        assert_eq!(answers(&mut core, actions, now), [limited("4m")], "{row}");

        let during = core.handle(prefix_from(2, command), at(60));
        assert_eq!(sent(&during), [], "{row}");
        assert_eq!(answers(&mut core, during, at(60)), [limited("3m")], "{row}");

        assert_eq!(core.handle(Event::Tick, at(240)), [], "{row}");
        let after = core.handle(prefix_from(3, command), at(240));
        assert_eq!(sent(&after).len(), 1, "{row}");
    }
}

// These commands keep a failed answer of their own for a minute.
#[test]
fn a_limit_goes_before_an_answer_that_a_command_keeps_of_a_failed_read() {
    for (command, read) in [
        ("!seen PolarBlunk", STATUS),
        ("!guildof PolarBlunk", Fetch::GuildOf(POLARBLUNK)),
        ("!guild stone masons", stone_masons()),
    ] {
        let (mut core, now) = knows_polarblunk();
        let at = |seconds| now + Duration::from_secs(seconds);
        let failed = check(&mut core, prefix_from(1, command), &no_answer, now);
        let shown = answers(&mut core, failed, now);
        assert_eq!(shown, [gc(UNAVAILABLE)], "{command}");
        core.handle(prefix_from(2, "!level PolarBlunk"), at(10));
        let paused = core.handle(throttled(profiles(POLARBLUNK), 20), at(10));
        assert_eq!(answers(&mut core, paused, at(10)), [limited("20s")]);

        let during = core.handle(prefix_from(3, command), at(17));
        let shown = answers(&mut core, during, at(17));
        assert_eq!(shown, [limited("13s")], "{command}");
        let after = core.handle(prefix_from(4, command), at(30));
        let shown = answers(&mut core, after, at(30));
        assert_eq!(shown, [gc(UNAVAILABLE)], "{command}");
        let later = core.handle(prefix_from(5, command), at(60));
        assert_eq!(sent(&later).len(), 1, "{command}: {read:?}");
    }
}

#[test]
fn top_week_names_the_wait_or_shows_old_data_and_starts_no_pause() {
    let old = "-# 500 guild experience in total · The Hypixel API didn't answer, so the guild \
               data is from <t:1700000003:R>";
    for (read_before, text) in [
        (
            false,
            "Hypixel limits the bridge right now. Try again in 15s.",
        ),
        (true, old),
    ] {
        let (mut core, mut now) = settled_core_with(Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        });
        if read_before {
            core.handle(top_week(), now);
            core.handle(fetched(GUILD, &guild_with(&[(STEVE, 500)])), now);
            now += Duration::from_secs(3_660);
        }
        core.handle(top_week(), now);
        let paused = core.handle(throttled(GUILD, 15), now);
        let card = super::top_week::shown(&paused, "t1");
        assert!(card.sections.join("\n").ends_with(text), "{paused:?}");
        let reset = now + Duration::from_secs(15);
        assert_eq!(fetches(&core.handle(Event::Tick, reset)), [] as [&Fetch; 0]);
        let after = core.handle(top_week(), reset);
        assert_eq!(fetches(&after), [&GUILD], "{read_before}");
    }
}

// The page of a panel reads the guild too, and its read goes on after the limit.
#[test]
fn a_page_that_reads_the_guild_waits_for_the_answer_that_top_week_got() {
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    });
    core.handle(top_week(), now);
    officer_opens(&mut core, now);
    super::member_card::picks(&mut core, STEVE.as_str(), now);
    let paused = core.handle(throttled(GUILD, 240), now);
    assert!(
        answered(&paused).ends_with("Hypixel limits the bridge right now. Try again in 4m."),
        "{paused:?}"
    );
    let reset = now + Duration::from_secs(240);
    assert_eq!(fetches(&core.handle(Event::Tick, reset)), [&GUILD]);
    let read = core.handle(fetched(GUILD, &guild_with(&[(STEVE, 500)])), reset);
    let answers = |action: &Action| matches!(action, Action::EditResponse { interaction: asked, .. } if *asked == interaction("t1"));
    assert!(!read.iter().any(answers), "{read:?}");
}

#[test]
fn next_rank_shows_an_unknown_level_and_the_waitlist_says_to_try_again() {
    let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
    let (mut core, now, _) = logged_in(start(rules));
    let level = profiles(ALEX);
    let checked = check(&mut core, asked("Alex"), &limited_at(&level), now);
    let text = "**Alex**'s next rank is **Elite**.\n⚠️ SkyBlock level 200 (not checked). Hypixel limits the bridge right now. Try again in 4m.";
    assert_eq!(answered(&checked), text);

    let (mut core, now) = connected_core_with(level_200());
    core.handle(pressed(8, "b1"), now);
    let paused = core.handle(throttled(profiles(STEVE), 15), now);
    assert_eq!(paused, [replaced("b1", TRY_AGAIN, RED)]);
    // The failure starts no pause of the level checks.
    let later = now + Duration::from_secs(1);
    let during = core.handle(pressed(8, "b2"), later);
    let expected = [deferred("b2"), replaced("b2", TRY_AGAIN, RED)];
    assert_eq!(during, expected);
    let after = core.handle(pressed(8, "b3"), now + Duration::from_secs(15));
    assert_eq!(sent(&after).len(), 1, "{after:?}");
}

// Officers see the request 3 seconds after it, as when Hypixel answers late.
#[test]
fn a_join_request_that_waits_for_the_same_read_does_not_get_the_failure() {
    let (mut core, now) = guild_from_level_200(true, false);
    core.handle(line(REQUEST), now);
    core.handle(prefix_from(1, "!level Steve"), now);
    let mut paused = core.handle(throttled(profiles(STEVE), 240), now);
    let shown = now + Duration::from_secs(3);
    paused.extend(core.handle(Event::Tick, shown));
    let late = "it didn't get the SkyBlock level in time";
    assert!(format!("{paused:?}").contains(late), "{paused:?}");
    assert_eq!(answers(&mut core, paused, shown), [limited("4m")]);

    let reset = now + Duration::from_secs(240);
    let again = core.handle(Event::Tick, reset);
    assert_eq!(fetches(&again), [&profiles(STEVE)]);
    let read = core.handle(fetched(profiles(STEVE), &profile(STEVE, 20_000)), reset);
    assert_eq!(answers(&mut core, read, reset), []);
}
