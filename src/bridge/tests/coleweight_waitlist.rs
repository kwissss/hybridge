use super::accounts::forcelink;
use super::auto_ranks::profile;
use super::coleweight::{asked, at_place, coleweight, has_none, hidden, throttled};
use super::lookups::{answered, profiles};
use super::panel::{member_press, panel_of, panel_press, text};
use super::player_links::press;
use super::waitlist::{open_waitlist, private, refused};
use super::waitlist_level::{
    JOINED, LEFT_FIRST, deferred, pressed, replaced, steve_is_queued, steve_joins,
};
use super::*;

const TRY_AGAIN: &str = "Hybridge couldn't check your Coleweight. Try again in a minute.";
const NO_PLACE_CHECK: &str = "⚠️ **The waitlist doesn't check Coleweight places** while Coleweight is off on the Commands page.";

// The open waitlist of a guild that asks for Coleweight place 5,000. Steve (8) and Alex (9) are linked.
fn least_5000() -> (Settings, Kept) {
    let (settings, kept) = open_waitlist();
    let settings = settings
        .with_coleweight(true)
        .with_max_coleweight_place(Some(5_000));
    (settings, kept)
}

fn steve_at(place: u32) -> Event {
    fetched(coleweight(STEVE), &at_place(place))
}

// Steve presses Join, which waits for his place.
fn steve_waits(core: &mut Core, now: Instant) {
    assert_eq!(
        core.handle(pressed(8, "b1"), now),
        [deferred("b1"), Action::Fetch(coleweight(STEVE))]
    );
}

#[test]
fn a_player_at_the_minimum_place_joins_the_queue() {
    let (mut core, now) = connected_core_with(least_5000());
    steve_waits(&mut core, now);
    assert_eq!(
        core.handle(steve_at(5_000), now),
        steve_joins("b1").as_slice()
    );
}

#[test]
fn a_player_without_the_place_cannot_join_the_queue() {
    let missed = "You're at Coleweight place 5,001, and the guild asks for the top 5,000. Press Join again once you reach it.";
    let turn_on = "Your SkyBlock API is hidden, so Hybridge can't check your Coleweight. Turn on Skills and Collections in the SkyBlock Menu under Settings, API Settings, then press Join again in a minute.";
    let none = "Hybridge couldn't check your Coleweight, because ninjune.dev has none for you.";
    for (label, answer, text) in [
        ("missed", steve_at(5_001), missed),
        ("hidden", fetched(coleweight(STEVE), &hidden()), turn_on),
        ("no Coleweight", has_none(STEVE), none),
        ("failed", answered(coleweight(STEVE), 502, ""), TRY_AGAIN),
        ("throttled", throttled(STEVE, None), TRY_AGAIN),
    ] {
        let (mut core, now) = connected_core_with(least_5000());
        steve_waits(&mut core, now);
        assert_eq!(
            core.handle(answer, now),
            [replaced("b1", text, RED)],
            "{label}"
        );
        assert!(!steve_is_queued(&mut core, now), "{label}");
    }
}

// A slow answer holds up nothing, because the member waits for it.
#[test]
fn a_slow_answer_still_puts_the_player_in_the_queue() {
    let (mut core, now) = connected_core_with(least_5000());
    steve_waits(&mut core, now);
    let later = now + Duration::from_secs(20);
    assert_eq!(
        core.handle(steve_at(12), later),
        steve_joins("b1").as_slice()
    );
}

#[test]
fn a_press_within_a_minute_of_a_failed_check_sends_no_request() {
    let (mut core, now) = connected_core_with(least_5000());
    steve_waits(&mut core, now);
    core.handle(answered(coleweight(STEVE), 502, ""), now);
    assert_eq!(
        core.handle(pressed(8, "b2"), now + Duration::from_secs(59)),
        [deferred("b2"), replaced("b2", TRY_AGAIN, RED)]
    );
    let after = core.handle(pressed(8, "b3"), now + Duration::from_secs(60));
    assert_eq!(asked(&after), [coleweight(STEVE)]);
}

#[test]
fn a_leave_during_the_place_check_withdraws_the_sign_up() {
    let (mut core, now) = connected_core_with(least_5000());
    steve_waits(&mut core, now);
    assert_eq!(
        core.handle(press("waitlist:leave", 8), now),
        [private(LEFT_FIRST), replaced("b1", LEFT_FIRST, GREEN)]
    );
    assert_eq!(core.handle(steve_at(12), now), []);
    assert!(!steve_is_queued(&mut core, now));
}

#[test]
fn a_link_that_moved_during_the_place_check_adds_nobody() {
    let (mut core, now) = connected_core_with(least_5000());
    core.handle(pressed(9, "b1"), now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Steve"), now);
    assert_eq!(
        core.handle(fetched(coleweight(ALEX), &at_place(12)), now),
        [replaced("b1", TRY_AGAIN, RED)]
    );
    assert_eq!(
        core.handle(press("waitlist:leave", 9), now),
        [refused("You are not on the waitlist.")]
    );
}

#[test]
fn a_guild_can_ask_for_a_level_and_a_place() {
    let both = || {
        let (settings, kept) = least_5000();
        connected_core_with((settings.with_min_level(200), kept))
    };
    let level = |experience| fetched(profiles(STEVE), &profile(STEVE, experience));
    let (mut core, now) = both();
    core.handle(pressed(8, "b1"), now);
    let after_level = without_player_history(core.handle(level(20_000), now));
    assert_eq!(after_level, [Action::Fetch(coleweight(STEVE))]);
    assert_eq!(core.handle(steve_at(12), now), steve_joins("b1").as_slice());
    // A player below the level is not looked up, so the service does not list them.
    let (mut core, now) = both();
    core.handle(pressed(8, "b1"), now);
    let low = without_player_history(core.handle(level(19_900), now));
    assert_eq!(asked(&low), []);
    assert_eq!(low.len(), 1);
}

#[test]
fn while_coleweight_is_off_the_waitlist_takes_sign_ups_unchecked() {
    let (settings, kept) = least_5000();
    let (mut core, now) = connected_core_with((settings.with_coleweight(false), kept));
    let mut expected = steve_joins("b1");
    expected[0] = private(JOINED);
    assert_eq!(core.handle(pressed(8, "b1"), now), expected);
}

#[test]
fn the_panel_says_when_the_waitlist_cannot_check_the_place() {
    let (settings, _) = least_5000();
    let off = settings.clone().with_coleweight(false);
    let no_minimum = off.clone().with_max_coleweight_place(None);
    let cases = [
        ("off", off.clone(), true),
        ("on", settings, false),
        ("no minimum", no_minimum, false),
        ("no waitlist", off.with_waitlist_channel(None), false),
    ];
    for (label, settings, noted) in cases {
        let (mut core, now) = ready_core_with((settings, least_5000().1));
        let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
        let opened = core.handle(open, now);
        let panel = panel_of(&opened);
        let quoted = text(panel).contains(&format!("> {NO_PLACE_CHECK}"));
        assert_eq!(quoted, noted, "{label}");
        assert_eq!(panel.color == YELLOW, noted, "{label}");
        let overview = core.handle(panel_press("area:overview", &[], "b1"), now);
        let listed = text(panel_of(&overview)).contains(&format!("↳ {NO_PLACE_CHECK}"));
        assert_eq!(listed, noted, "{label}");
    }
}
