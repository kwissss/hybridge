use super::account_leaves::KICKED;
use super::fun::{alex_types, steve_types};
use super::live_answers::told;
use super::lookups::{answers, prefix_from, uuid};
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::name_changes::{members_with_dots, mojang_fails};
use super::old_name_bridge::guild_named;
use super::other_guild::{World, moved};
use super::other_guild_commands::MUST_CONFIRM;
use super::player_directory::guild_with;
use super::player_links::{directory_knows, link, uuid_for};
use super::request_limits::throttled;
use super::worst_names::{Row, types};
use super::*;

const MINUTE: Duration = Duration::from_secs(60);
const MISSING: &str = "The Hypixel API didn't answer, so the guild data is missing.";
const NO_BOB: &str = "Hypixel's guild data doesn't have Bob.";
const STEVE_EARNED: &str = "gc Steve earned 45,678 guild experience in 7 days.";

// The player directory knows the players, and member 7 is linked to Steve. The core has no guild
// data.
fn kept() -> Kept {
    Kept {
        player_names: directory_knows(&["Steve", "Alex", "Bob"]),
        links: vec![link(7, "Steve")],
        ..Kept::default()
    }
}

fn gexp_core() -> (Core, Instant) {
    settled_core_with(kept())
}

fn guild_answers(core: &mut Core, members: &[(PlayerUuid, u64)], now: Instant) -> Vec<Action> {
    let answer = fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild_with(members));
    core.handle(answer, now)
}

fn guild_fails(core: &mut Core, now: Instant) -> Vec<Action> {
    let failure = fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None);
    core.handle(failure, now)
}

const NOTHING: Vec<Action> = Vec::new();

fn reads_guild(actions: &[Action]) -> bool {
    fetches(actions).contains(&&Fetch::Guild(BRIDGE_ACCOUNT))
}

#[test]
fn gexp_shows_the_guild_experience_of_a_player_or_of_the_one_who_asks() {
    for asks in [
        steve_types("!gexp"),
        steve_types("!gexp me"),
        alex_types("!gexp Steve"),
        prefix_from(7, "!gexp"),
        prefix_from(8, "!gexp steve"),
        // a profile has no guild experience of its own
        steve_types("!gexp Steve apple"),
    ] {
        let (mut core, now) = gexp_core();
        let mut actions = core.handle(asks, now);
        assert!(reads_guild(&actions), "{actions:?}");
        let experience = [(STEVE, 45_678), (ALEX, 900)];
        actions.extend(guild_answers(&mut core, &experience, now));
        assert_eq!(answers(&mut core, actions, now), [gc(&STEVE_EARNED[3..])]);
    }
}

#[test]
fn a_bridge_channel_shows_the_player_and_the_guild_experience_in_bold() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(line, STEVE_EARNED);
    assert_eq!(
        post,
        "**Steve** earned **45,678** guild experience in 7 days."
    );
}

#[test]
fn a_member_without_guild_experience_earned_0() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 0)], now));
    assert_eq!(
        answers(&mut core, actions, now),
        [gc("Steve earned 0 guild experience in 7 days.")]
    );
}

#[test]
fn a_player_outside_the_guild_gets_told_so() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp Bob"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    assert_eq!(
        answers(&mut core, actions, now),
        [gc("Bob isn't in the guild.")]
    );
}

// The guild data can be an hour old, so it can lack a member who joined since.
#[test]
fn a_member_who_joined_after_the_read_is_not_told_to_be_outside() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    answers(&mut core, actions, now);
    let joined = now + MINUTE;
    core.handle(line("[VIP] Bob joined the guild!"), joined);
    let later = now + 2 * MINUTE;
    let actions = core.handle(steve_types("!gexp Bob"), later);
    let (_, post) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(post, NO_BOB);
}

#[test]
fn a_member_who_left_after_the_read_is_not_in_the_guild() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(
        &mut core,
        &[(STEVE, 45_678), (BOB, 900)],
        now,
    ));
    answers(&mut core, actions, now);
    core.handle(line("[VIP] Bob left the guild!"), now + MINUTE);
    let later = now + 2 * MINUTE;
    let actions = core.handle(steve_types("!gexp Bob"), later);
    assert_eq!(
        answers(&mut core, actions, later),
        [gc("Bob isn't in the guild.")]
    );
}

// The bridge missed the kick of Bob, so only the next member list shows it.
#[test]
fn a_member_whom_only_the_member_list_shows_as_gone_is_not_in_the_guild() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp Bob"), now);
    let experience = [(STEVE, 45_678), (BOB, 900)];
    actions.extend(guild_answers(&mut core, &experience, now));
    let earned = "gc Bob earned 900 guild experience in 7 days.";
    let (line, _) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(line, earned);

    // The API fails from then on, so the guild data from before the list stays.
    let later = now + 6 * 60 * MINUTE;
    member_list_came(&mut core, later);
    let mut actions = core.handle(prefix_from(7, "!gexp Bob"), later);
    actions.extend(guild_fails(&mut core, later));
    let (_, post) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(post, "Bob isn't in the guild.");
}

#[test]
fn before_the_first_member_list_nobody_is_told_to_be_outside() {
    let mut core = core_from((settings(), kept()));
    let now = Instant::now();
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    core.handle(line(ACCOUNT_JOINED), now);
    let mut actions = core.handle(prefix_from(7, "!gexp Bob"), now);
    assert!(reads_guild(&actions), "{actions:?}");
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    let (_, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(post, NO_BOB);
}

// The member list has him until the next one, so the bridge can't tell a kick from a late join.
#[test]
fn a_listed_member_whom_new_guild_data_lacks_gets_no_number() {
    let (mut core, now) = gexp_core();
    core.handle(line("[VIP] Bob joined the guild!"), now);
    let mut actions = core.handle(prefix_from(7, "!gexp Bob"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    let (_, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(post, NO_BOB);
}

fn list_shows(core: &mut Core, name: &str, outcome: Event, now: Instant) {
    core.handle(Event::Tick, now);
    for event in members_with_dots(&["TIDEWATERRRRRRRR", "Steve", name], false) {
        core.handle(event, now);
    }
    core.handle(outcome, now);
}

// Zed can be a new name of Bob.
#[test]
fn a_listed_name_whose_lookup_failed_leaves_open_who_is_in_the_guild() {
    let (mut core, now) = gexp_core();
    let later = now + 6 * 60 * MINUTE;
    list_shows(&mut core, "Zed", mojang_fails("zed"), later);
    let mut actions = core.handle(prefix_from(7, "!gexp Bob"), later);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], later));
    let (_, post) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(post, NO_BOB);
}

// The guild data is from long before the list, so it doesn't show whose old name OldBob is.
#[test]
fn a_listed_old_name_leaves_open_who_is_in_the_guild() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(prefix_from(7, "!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    answers(&mut core, actions, now);
    let later = now + 6 * 60 * MINUTE;
    list_shows(&mut core, "OldBob", no_player("oldbob"), later);
    let mut actions = core.handle(prefix_from(7, "!gexp Bob"), later);
    actions.extend(guild_fails(&mut core, later));
    let (_, post) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(post, format!("{NO_BOB}\n-# Updated <t:1700000003:R>."));
}

#[test]
fn two_players_wait_for_the_same_read() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    let second = core.handle(alex_types("!gexp"), now);
    assert!(!reads_guild(&second), "{second:?}");
    actions.extend(second);
    actions.extend(guild_answers(
        &mut core,
        &[(STEVE, 45_678), (ALEX, 900)],
        now,
    ));
    assert_eq!(
        answers(&mut core, actions, now),
        [
            gc(&STEVE_EARNED[3..]),
            gc("Alex earned 900 guild experience in 7 days.")
        ]
    );
    // A later answer finds nobody who waits.
    let again = guild_answers(&mut core, &[(STEVE, 45_678)], now);
    assert_eq!(sends(again), NOTHING);
}

#[test]
fn within_an_hour_the_kept_guild_data_answers() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    answers(&mut core, actions, now);
    let later = now + 59 * MINUTE;
    let actions = core.handle(steve_types("!gexp"), later);
    assert!(!reads_guild(&actions), "{actions:?}");
    let (line, post) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(line, STEVE_EARNED);
    assert_eq!(
        post,
        "**Steve** earned **45,678** guild experience in 7 days.\n-# Updated <t:1700000003:R>."
    );
    let old = core.handle(steve_types("!gexp"), now + 61 * MINUTE);
    assert!(reads_guild(&old), "{old:?}");
}

#[test]
fn after_a_failed_read_the_last_guild_data_shows_its_age() {
    for (hours, age) in [(2, "2h"), (23, "23h")] {
        let (mut core, now) = gexp_core();
        let mut actions = core.handle(steve_types("!gexp"), now);
        actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
        answers(&mut core, actions, now);
        let later = now + hours * 60 * MINUTE;
        let mut actions = core.handle(steve_types("!gexp"), later);
        actions.extend(guild_fails(&mut core, later));
        let (line, post) = told(shown_over_time(&mut core, actions, later));
        assert_eq!(line, format!("{STEVE_EARNED} ({age} old)"));
        assert!(
            post.ends_with("7 days.\n-# Updated <t:1700000003:R>."),
            "{post}"
        );
        // For 5 minutes, the next question sends no new read.
        let soon = later + 4 * MINUTE;
        let actions = core.handle(steve_types("!gexp"), soon);
        assert!(!reads_guild(&actions), "{actions:?}");
        let (line, _) = told(shown_over_time(&mut core, actions, soon));
        assert_eq!(line, format!("{STEVE_EARNED} ({age} old)"));
    }
}

#[test]
fn guild_data_of_a_day_ago_answers_no_question() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
    answers(&mut core, actions, now);
    let later = now + 24 * 60 * MINUTE;
    let mut actions = core.handle(steve_types("!gexp"), later);
    actions.extend(guild_fails(&mut core, later));
    let (line, _) = told(shown_over_time(&mut core, actions, later));
    assert_eq!(line, format!("gc {MISSING}"));
}

#[test]
fn a_failed_first_read_says_so_and_pauses_the_next_one() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(steve_types("!gexp"), now);
    actions.extend(guild_fails(&mut core, now));
    assert_eq!(answers(&mut core, actions, now), [gc(MISSING)]);
    let soon = now + 4 * MINUTE;
    let actions = core.handle(alex_types("!gexp"), soon);
    assert!(!reads_guild(&actions), "{actions:?}");
    assert_eq!(answers(&mut core, actions, soon), [gc(MISSING)]);
}

// Hypixel limits the bridge for 4 minutes at the read, and `!gexp` doesn't wait for them.
#[test]
fn during_a_limit_gexp_names_the_wait_or_shows_old_data_and_starts_no_pause() {
    let old = format!("{STEVE_EARNED} (2h old)");
    let limited =
        |minutes: u8| format!("gc Hypixel limits the bridge right now. Try again in {minutes}m.");
    for (read_before, texts) in [
        (false, [limited(4), limited(3)]),
        (true, [old.clone(), old]),
    ] {
        let (mut core, mut now) = gexp_core();
        if read_before {
            let mut actions = core.handle(steve_types("!gexp"), now);
            actions.extend(guild_answers(&mut core, &[(STEVE, 45_678)], now));
            answers(&mut core, actions, now);
            now += 120 * MINUTE;
        }
        let mut actions = core.handle(steve_types("!gexp"), now);
        actions.extend(core.handle(throttled(Fetch::Guild(BRIDGE_ACCOUNT), 240), now));
        let (line, _) = told(shown_over_time(&mut core, actions, now));
        assert_eq!(line, texts[0]);

        let during = now + MINUTE;
        let actions = core.handle(alex_types("!gexp Steve"), during);
        assert!(!reads_guild(&actions), "{actions:?}");
        let (line, _) = told(shown_over_time(&mut core, actions, during));
        assert_eq!(line, texts[1]);

        let reset = now + 4 * MINUTE;
        assert!(!reads_guild(&core.handle(Event::Tick, reset)));
        let after = core.handle(steve_types("!gexp"), reset);
        assert!(reads_guild(&after), "{after:?}");
    }
}

// Carl is a member of the other guild, and Steve of the bridge's guild.
#[test]
fn before_an_admin_confirms_another_guild_gexp_tells_nobody_that_they_are_outside() {
    let asks = |world: &mut World, command: &str| {
        let mut actions = world.handle(line(&format!("Guild > Carl [Member]: {command}")));
        if reads_guild(&actions) {
            let guild = guild_named("MyGuild", &[BRIDGE_ACCOUNT, CARL]);
            actions.extend(world.handle(guild));
        }
        let (line, _) = told(shown_over_time(&mut world.core, actions, world.now));
        world.wait(10);
        line
    };
    let refused = format!("gc {MUST_CONFIRM}");
    let mut world = World::new("other-guild-gexp");
    moved(&mut world);
    assert_eq!(asks(&mut world, "!gexp"), refused);

    let mut world = World::new("other-guild-gexp-kept");
    let mut actions = world.handle(steve_types("!gexp"));
    actions.extend(guild_answers(
        &mut world.core,
        &[(STEVE, 45_678)],
        world.now,
    ));
    let (line, _) = told(shown_over_time(&mut world.core, actions, world.now));
    assert_eq!(line, STEVE_EARNED);
    moved(&mut world);
    assert_eq!(asks(&mut world, "!gexp"), refused);
    // Alex joined the bridge's guild after the read.
    assert_eq!(asks(&mut world, "!gexp Alex"), refused);
    assert_eq!(asks(&mut world, "!gexp Steve"), STEVE_EARNED);
    world.now += 5 * 60 * MINUTE;
    let old = format!("{STEVE_EARNED} (5h old)");
    assert_eq!(asks(&mut world, "!gexp Steve"), old);
    world.now += 19 * 60 * MINUTE;
    assert_eq!(asks(&mut world, "!gexp Steve"), refused);
}

fn bridge_answer(core: &mut Core, now: Instant) -> String {
    let actions = core.handle(prefix_from(7, "!gexp"), now);
    assert!(!reads_guild(&actions), "{actions:?}");
    let (_, post) = told(shown_over_time(core, actions, now));
    post
}

// The same errors as those of /top week.
#[test]
fn gexp_says_what_it_needs_and_asks_no_api() {
    let no_key = "Guild experience in 7 days needs a Hypixel key. The person who hosts the bridge can set one.";
    // Carl's name would need a lookup.
    for asks in ["!gexp", "!gexp Carl"] {
        let (mut core, now) = settled_core_with((settings().with_lookups(false), kept()));
        let actions = core.handle(steve_types(asks), now);
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new(), "{asks}");
        assert_eq!(answers(&mut core, actions, now), [gc(no_key)], "{asks}");
    }

    let (mut core, now) = gexp_core();
    core.handle(line(KICKED), now);
    let shown = bridge_answer(&mut core, now);
    assert_eq!(shown, "The bridge account isn't in a guild.");

    // The question comes before the first login, and the answer goes out once the game takes lines.
    let mut core = core_from((settings(), kept()));
    let now = Instant::now();
    let mut actions = core.handle(prefix_from(7, "!gexp"), now);
    actions.extend(core.handle(account_login("TIDEWATERRRRRRRR"), now));
    actions.extend(core.handle(Event::Connected(Side::Minecraft), now));
    let (_, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(post, "The bridge is not connected to Hypixel.");
}

// The name of the player comes from Mojang, and the bridge account leaves its guild meanwhile.
#[test]
fn a_kick_while_the_name_is_looked_up_leaves_no_question_open() {
    let (mut core, now) = gexp_core();
    let mut actions = core.handle(prefix_from(7, "!gexp Carl"), now);
    assert!(fetches(&actions).contains(&&uuid("carl")), "{actions:?}");
    core.handle(line(KICKED), now);
    let carl = format!(r#"{{"id":"{}","name":"Carl"}}"#, uuid_for("Carl"));
    actions.extend(core.handle(fetched(uuid("carl"), &carl), now));
    assert!(!reads_guild(&actions), "{actions:?}");
    let (_, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(post, "The bridge account isn't in a guild.");
}

#[test]
fn a_member_without_a_link_learns_how_to_name_a_player() {
    let (mut core, now) = gexp_core();
    let actions = core.handle(prefix_from(8, "!gexp"), now);
    assert!(!reads_guild(&actions), "{actions:?}");
    let hint = "Name a player, for example !gexp PolarBlunk, or link your Minecraft account with \
                /link.";
    assert_eq!(answers(&mut core, actions, now), [gc(hint)]);
}

pub(super) const GUILD_EXPERIENCE_ROWS: &[Row] = &[(
    "gexp",
    |player| {
        let (core, now) = settled_core_with(Kept {
            player_names: directory_knows(&[player]),
            ..Kept::default()
        });
        let guild = guild_with(&[(uuid_for(player), 9_999_999_999)]);
        let answer = fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild);
        (core, now, vec![types(player, "!gexp"), answer])
    },
    &["{player} earned 9,999,999,999 guild experience in 7 days."],
)];
