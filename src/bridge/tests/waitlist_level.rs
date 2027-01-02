use super::accounts::forcelink;
use super::auto_ranks::profile;
use super::best_levels::new_profile_selected;
use super::lookups::{HYPIXEL_NO_PROFILES, answered, profiles};
use super::panel::{member_press, panel_of, panel_press, text};
use super::player_links::{id, press};
use super::request_causes::logged;
use super::waitlist::{ONE, edited, open_waitlist, private, refused, saved, sign_up_ref};
use super::*;

pub(super) const JOINED: &str =
    "You're number 1 on the waitlist. You get a DM when a slot is yours.";
pub(super) const TRY_AGAIN: &str =
    "Hybridge couldn't check your SkyBlock level. Try again in a minute.";
const NO_LEVEL_CHECK: &str =
    "⚠️ **The waitlist doesn't check SkyBlock levels** until Hybridge has a Hypixel API key.";

// The open waitlist of a guild that asks for SkyBlock level 200. Steve (8) and Alex (9) are linked.
pub(super) fn level_200() -> (Settings, Kept) {
    let (settings, kept) = open_waitlist();
    (settings.with_min_level(200), kept)
}

pub(super) fn pressed(member: u64, token: &str) -> Event {
    let Event::Press(press) = press("waitlist:join", member) else {
        panic!("a press");
    };
    Event::Press(Press {
        interaction: interaction(token),
        ..press
    })
}

pub(super) fn deferred(token: &str) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: Response::Deferred { ephemeral: true },
    }
}

pub(super) fn replaced(token: &str, text: &str, color: u32) -> Action {
    Action::EditResponse {
        interaction: interaction(token),
        card: answer("Waitlist", text, color),
    }
}

// Steve joins the queue, and the bridge looks for a free slot.
pub(super) fn steve_joins(token: &str) -> [Action; 4] {
    [
        replaced(token, JOINED, GREEN),
        saved(&[8], Some(sign_up_ref())),
        edited(ONE, "**1** player is waiting."),
        Action::SendInGame("g info".into()),
    ]
}

// Steve presses Join, which waits for his level.
fn steve_waits(core: &mut Core, now: Instant) {
    assert_eq!(
        core.handle(pressed(8, "b1"), now),
        [
            deferred("b1"),
            logged("profiles", HypixelKey::Application, Cause::Waitlist(id(8))),
            Action::Fetch(profiles(STEVE)),
        ]
    );
}

fn steve_has(experience: u64) -> Event {
    fetched(profiles(STEVE), &profile(STEVE, experience))
}

// Whether Steve is in the queue, which Leave tells.
pub(super) fn steve_is_queued(core: &mut Core, now: Instant) -> bool {
    core.handle(press("waitlist:leave", 8), now)[0] == private("You left the waitlist.")
}

pub(super) const LEFT_FIRST: &str = "You pressed Leave, so you didn't join the waitlist.";

#[test]
fn a_leave_during_the_level_check_withdraws_the_sign_up() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(core.handle(pressed(8, "b2"), now), [deferred("b2")]);
    assert_eq!(
        core.handle(press("waitlist:leave", 8), now),
        [
            private(LEFT_FIRST),
            replaced("b1", LEFT_FIRST, GREEN),
            replaced("b2", LEFT_FIRST, GREEN),
        ]
    );
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        []
    );
    assert!(!steve_is_queued(&mut core, now));
}

#[test]
fn a_join_after_a_leave_during_the_level_check_counts() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    core.handle(press("waitlist:leave", 8), now);
    assert_eq!(core.handle(pressed(8, "b2"), now), [deferred("b2")]);
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        steve_joins("b2").as_slice()
    );
}

// Otherwise Join and Leave in turn would send a request each time during an outage.
#[test]
fn a_level_check_that_fails_after_a_leave_still_pauses_the_checks() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    core.handle(press("waitlist:leave", 8), now);
    assert_eq!(
        core.handle(answered(profiles(STEVE), 500, ""), now),
        Vec::<Action>::new()
    );
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [refused(TRY_AGAIN)]
    );
}

// Alex takes over the link to Steve while Steve's own press waits for the level.
#[test]
fn a_leave_keeps_the_sign_up_of_another_member_who_waits_for_the_same_level() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Steve"), now);
    assert_eq!(core.handle(pressed(9, "b2"), now), [deferred("b2")]);
    core.handle(press("waitlist:leave", 8), now);
    let found = without_player_history(core.handle(steve_has(20_000), now));
    assert_eq!(found[0], replaced("b2", JOINED, GREEN));
    assert_eq!(found[1], saved(&[9], Some(sign_up_ref())));
}

// The minimum level goes away while the first press waits, so the second one joins at once.
#[test]
fn a_leave_from_the_queue_withdraws_a_sign_up_that_still_waits() {
    let (mut core, now) = ready_core_with(level_200());
    steve_waits(&mut core, now);
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("text:joining.min_level", &["0"], "b3"), now);
    core.handle(pressed(8, "b2"), now);
    let left = core.handle(press("waitlist:leave", 8), now);
    assert_eq!(left[0], private("You left the waitlist."));
    assert_eq!(left[1], replaced("b1", LEFT_FIRST, GREEN));
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        []
    );
    assert!(!steve_is_queued(&mut core, now));
}

// 100 experience is one SkyBlock level.
#[test]
fn a_player_below_the_minimum_level_cannot_join_the_queue() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(
        without_player_history(core.handle(steve_has(18_099), now)),
        [replaced(
            "b1",
            "You're level 180, and the guild asks for 200. Press Join again once you reach it. Hybridge can read your profile again <t:1700003602:R>.",
            RED
        )]
    );
    assert!(!steve_is_queued(&mut core, now));
}

#[test]
fn a_player_at_the_minimum_level_joins_the_queue() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        steve_joins("b1").as_slice()
    );
}

// The selected profile has level 12, and the best one 539.
#[test]
fn the_best_profile_counts_for_the_minimum_level() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    let read = fetched(profiles(STEVE), &new_profile_selected(STEVE));
    assert_eq!(
        without_player_history(core.handle(read, now)),
        steve_joins("b1").as_slice()
    );
}

#[test]
fn a_player_without_a_skyblock_profile_cannot_join_the_queue() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(
        without_player_history(core.handle(fetched(profiles(STEVE), HYPIXEL_NO_PROFILES), now)),
        [replaced(
            "b1",
            "You have no SkyBlock profile, and the guild asks for level 200. Press Join again once you reach it. Hybridge can read your profile again <t:1700003602:R>.",
            RED
        )]
    );
    assert!(!steve_is_queued(&mut core, now));
}

#[test]
fn a_refused_player_can_join_once_the_profile_is_read_again() {
    let (mut core, now) = connected_core_with(level_200());
    let at = |seconds| now + Duration::from_secs(seconds);
    steve_waits(&mut core, now);
    let refused = "You're level 180, and the guild asks for 200. Press Join again once you reach it. Hybridge can read your profile again <t:1700003602:R>.";
    core.handle(steve_has(18_099), now);
    assert_eq!(
        without_saves(core.handle(pressed(8, "b2"), at(3599))),
        [deferred("b2"), replaced("b2", refused, RED)]
    );
    steve_waits(&mut core, at(3600));
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), at(3600))),
        steve_joins("b1").as_slice()
    );
}

// The pause covers every player, so an outage gets no request for each press.
#[test]
fn a_failed_level_check_adds_nobody_and_pauses_the_checks_for_a_minute() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(
        core.handle(answered(profiles(STEVE), 500, ""), now),
        [replaced("b1", TRY_AGAIN, RED)]
    );
    assert!(!steve_is_queued(&mut core, now));
    let within = now + Duration::from_secs(59);
    for member in [8, 9] {
        assert_eq!(
            core.handle(press("waitlist:join", member), within),
            [refused(TRY_AGAIN)],
            "{member}"
        );
    }
    let after = now + Duration::from_secs(60);
    steve_waits(&mut core, after);
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), after)),
        steve_joins("b1").as_slice()
    );
}

#[test]
fn two_quick_presses_add_the_player_once() {
    let (mut core, now) = connected_core_with(level_200());
    steve_waits(&mut core, now);
    assert_eq!(core.handle(pressed(8, "b2"), now), [deferred("b2")]);
    let mut expected = Vec::from(steve_joins("b1"));
    expected.insert(
        3,
        replaced("b2", "You are number 1 on the waitlist.", GREEN),
    );
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        expected
    );
}

#[test]
fn a_join_without_a_minimum_level_asks_hypixel_nothing() {
    let (settings, kept) = open_waitlist();
    let (mut core, now) = connected_core_with((settings.with_min_level(0), kept));
    let mut expected = steve_joins("b1");
    expected[0] = private(JOINED);
    assert_eq!(core.handle(pressed(8, "b1"), now), expected);
}

#[test]
fn a_join_without_an_api_key_needs_no_level() {
    let (settings, kept) = level_200();
    let (mut core, now) = connected_core_with((settings.with_lookups(false), kept));
    let mut expected = steve_joins("b1");
    expected[0] = private(JOINED);
    assert_eq!(core.handle(pressed(8, "b1"), now), expected);
}

// The Guild key does not read Steve, who is outside the guild.
#[test]
fn a_join_with_only_a_guild_key_needs_no_level() {
    let (settings, kept) = level_200();
    let settings = settings.with_lookups(false).with_guild_key(true);
    let (mut core, now) = connected_core_with((settings, kept));
    let mut expected = steve_joins("b1");
    expected[0] = private(JOINED);
    assert_eq!(core.handle(pressed(8, "b1"), now), expected);
}

#[test]
fn with_only_a_guild_key_the_panel_says_why_the_waitlist_cannot_check_the_level() {
    let (settings, kept) = level_200();
    let settings = settings.with_lookups(false).with_guild_key(true);
    let (mut core, now) = ready_core_with((settings, kept));
    let opened = core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&opened));
    let note = "> ⚠️ **The waitlist doesn't check SkyBlock levels** because the Guild key reads only guild members and the API key is missing.";
    assert!(shown.contains(note), "{shown}");
}

#[test]
fn the_waitlist_can_close_during_the_level_check() {
    let (mut core, now) = ready_core_with(level_200());
    steve_waits(&mut core, now);
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("set:joining.waitlist_channel", &[], "b3"), now);
    assert_eq!(
        without_player_history(core.handle(steve_has(20_000), now)),
        [replaced("b1", "The waitlist is closed.", RED)]
    );
}

// The level belongs to the player whom the member was linked to at the press.
#[test]
fn a_link_that_moved_during_the_level_check_adds_nobody() {
    let (mut core, now) = connected_core_with(level_200());
    core.handle(pressed(9, "b1"), now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Steve"), now);
    assert_eq!(
        without_player_history(core.handle(fetched(profiles(ALEX), &profile(ALEX, 20_000)), now)),
        [replaced("b1", TRY_AGAIN, RED)]
    );
    assert_eq!(
        core.handle(press("waitlist:leave", 9), now),
        [refused("You are not on the waitlist.")]
    );
}

#[test]
fn players_in_the_queue_stay_when_the_minimum_level_rises() {
    let (settings, mut kept) = open_waitlist();
    kept.waitlist.queue = vec![super::player_links::id(8)];
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("text:joining.min_level", &["200"], "b2"), now);
    assert_eq!(
        core.handle(press("waitlist:join", 8), now),
        [private("You are number 1 on the waitlist.")]
    );
}

#[test]
fn the_panel_and_the_status_card_say_when_the_waitlist_cannot_check_the_level() {
    let (settings, _) = level_200();
    let no_key = settings.clone().with_lookups(false);
    let cases = [
        ("no key", no_key.clone(), true),
        ("a key", settings, false),
        ("no minimum", no_key.clone().with_min_level(0), false),
        ("no waitlist", no_key.with_waitlist_channel(None), false),
    ];
    for (label, settings, noted) in cases {
        for role in [ADMIN_ROLE, OFFICER_ROLE] {
            let (mut core, now) = ready_core_with((settings.clone(), level_200().1));
            let opened = core.handle(member_press("open:joining", &[], &[role], false, "t1"), now);
            let panel = panel_of(&opened);
            let shown = text(panel);
            let quoted = shown.contains(&format!("> {NO_LEVEL_CHECK}"));
            assert_eq!(quoted, noted, "{label}: {shown}");
            assert_eq!(panel.color == YELLOW, noted, "{label}");
            let overview = core.handle(panel_press("area:overview", &[], "b1"), now);
            let shown = text(panel_of(&overview));
            let listed = shown.contains(&format!("↳ {NO_LEVEL_CHECK}"));
            assert_eq!(listed, noted, "{label}: {shown}");
        }
        let (mut core, now) = ready_core_with((settings, level_200().1));
        core.handle(
            member_press("open:channels", &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        let set = core.handle(panel_press("set:discord.log_channel", &["555"], "b1"), now);
        let card = set.iter().find_map(|action| match action {
            Action::Alert {
                kind: AlertKind::BridgeStatus,
                card,
                ..
            } => Some(card.sections.join("\n")),
            _ => None,
        });
        let card = card.expect("a status card");
        let listed = card.contains(&format!("↳ {NO_LEVEL_CHECK}"));
        assert_eq!(listed, noted, "{label}: {card}");
    }
}
