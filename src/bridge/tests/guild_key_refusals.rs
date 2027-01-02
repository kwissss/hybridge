// What the bridge does when Hypixel refuses a request with one of its two keys.
use super::accounts::link_slash;
use super::guild_keys::{
    APPLICATION, GUILD, ONLY_MEMBERS, keys, sent, steve_in_the_guild, top_week,
};
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::{BRIDGE_ACCOUNT, feed, four_members};
use super::panel::{open, panel_of, panel_press, text};
use super::player_directory::guild_with;
use super::rejected_keys::API_KEY_REFUSED;
use super::request_causes::logged as logged_request;
use super::*;

pub(super) const OUTSIDE: &str = "Target is outside this key's guild";
pub(super) const CLOSED: &str = "This endpoint is not available to guild keys";
pub(super) const INVALID: &str = "Invalid API key";
const NOT_AVAILABLE: &str = "The Hypixel API is not available. Try again later.";

pub(super) fn refused(fetch: Fetch, cause: &str) -> Event {
    let body = format!(r#"{{"success":false,"cause":"{cause}"}}"#);
    fetched_with_limit(fetch, 403, &body, None)
}

pub(super) fn alerts(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

fn logged(fetch: Fetch, cause: &str) -> Action {
    Action::LogRefusedFetch {
        fetch,
        cause: cause.into(),
    }
}

fn asks_for_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    let asked = core.handle(prefix_from(1, "!level Steve"), now);
    assert_eq!(sent(&asked), [(profiles(STEVE), GUILD)]);
    asked
}

pub(super) fn bridge_page(core: &mut Core, now: Instant) -> String {
    open(core, now);
    text(panel_of(
        &core.handle(panel_press("area:bridge_topic", &[], "b1"), now),
    ))
}

#[test]
fn a_player_refused_as_outside_the_guild_is_asked_once_with_the_application_key() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let mut asked = asks_for_steve(&mut core, now);
    let again = core.handle(refused(profiles(STEVE), OUTSIDE), now);
    let cause = Cause::Command("level", Person::Discord(NonZeroU64::new(1).unwrap()));
    assert_eq!(
        again,
        [
            logged_request("profiles", APPLICATION, cause),
            Action::Fetch(profiles(STEVE)),
        ]
    );
    // The same refusal of the application key ends the lookup.
    let ended = core.handle(refused(profiles(STEVE), OUTSIDE), now);
    assert_eq!(sent(&ended), []);
    asked.extend(ended);
    assert_eq!(answers(&mut core, asked, now), [gc(API_KEY_REFUSED)]);
}

#[test]
fn with_only_the_guild_key_a_player_refused_as_outside_the_guild_gets_the_reason() {
    let (mut core, now) = steve_in_the_guild(keys(false, true));
    let mut asked = asks_for_steve(&mut core, now);
    let ended = core.handle(refused(profiles(STEVE), OUTSIDE), now);
    assert_eq!((sent(&ended), alerts(&ended)), (vec![], vec![]));
    asked.extend(ended);
    assert_eq!(answers(&mut core, asked, now), [gc(ONLY_MEMBERS)]);
}

#[test]
fn an_endpoint_that_is_closed_to_guild_keys_fails_the_lookup_and_leaves_the_key_working() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let mut asked = asks_for_steve(&mut core, now);
    let ended = core.handle(refused(profiles(STEVE), CLOSED), now);
    assert_eq!((sent(&ended), alerts(&ended)), (vec![], vec![]));
    assert!(
        ended.contains(&logged(profiles(STEVE), CLOSED)),
        "{ended:?}"
    );
    asked.extend(ended);
    assert_eq!(answers(&mut core, asked, now), [gc(NOT_AVAILABLE)]);
    let page = bridge_page(&mut core, now);
    assert!(page.contains("Guild key: **working**"), "{page}");
}

#[test]
fn a_refused_guild_read_does_not_go_to_the_application_key() {
    for (cause, alerted) in [(OUTSIDE, 1), (CLOSED, 0)] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        let guild = Fetch::Guild(BRIDGE_ACCOUNT);
        let asked = core.handle(top_week(), now);
        assert_eq!(sent(&asked), [(guild.clone(), GUILD)]);
        let ended = core.handle(refused(guild.clone(), cause), now);
        assert_eq!(sent(&ended), [], "{cause}");
        assert_eq!(alerts(&ended).len(), alerted, "{cause}");
        assert!(ended.contains(&logged(guild, cause)), "{ended:?}");
        assert!(
            ended
                .iter()
                .any(|action| matches!(action, Action::EditResponse { .. })),
            "{ended:?}"
        );
    }
}

pub(super) const ELSEWHERE: &str = "for another guild than the bridge account's";

fn elsewhere_alert(at: u64) -> Action {
    let facts = [
        (
            "Reason",
            "The Guild key is for another guild than the bridge account's, so the guild data is missing.",
        ),
        (
            "What to do",
            "Ask the guild owner for a Guild key of this guild. Set it as `HYBRIDGE__HYPIXEL__GUILD_KEY` on the host. Restart Hybridge.",
        ),
    ];
    let header = "Guild key for another guild";
    bridge_alert(AlertKind::ApiKeyRefused, header, RED, &facts, at)
}

// A failed read of the guild pauses the next one for 5 minutes.
fn guild_read_ends(core: &mut Core, answer: Event, now: Instant) -> Vec<Action> {
    let asked = core.handle(top_week(), now);
    assert_eq!(sent(&asked), [(Fetch::Guild(BRIDGE_ACCOUNT), GUILD)]);
    core.handle(answer, now)
}

fn guild_read_refused(core: &mut Core, cause: &str, now: Instant) -> Vec<Action> {
    guild_read_ends(core, refused(Fetch::Guild(BRIDGE_ACCOUNT), cause), now)
}

fn shows_guild_key(core: &mut Core, state: &str, now: Instant) {
    let overview = text(&open(core, now));
    assert!(
        overview.contains(&format!("Guild key: {state}\n")),
        "{overview}"
    );
    let page = bridge_page(core, now);
    assert!(page.contains(&format!("Guild key: **{state}**")), "{page}");
}

#[test]
fn a_guild_key_of_another_guild_alerts_once_and_shows_on_the_panel() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let first = guild_read_refused(&mut core, OUTSIDE, now);
    assert_eq!(alerts(&first), [&elsewhere_alert(3)]);
    shows_guild_key(&mut core, ELSEWHERE, now);
    let later = now + Duration::from_secs(300);
    let second = guild_read_refused(&mut core, OUTSIDE, later);
    assert_eq!(alerts(&second), Vec::<&Action>::new());
    assert!(second.contains(&logged(Fetch::Guild(BRIDGE_ACCOUNT), OUTSIDE)));
    shows_guild_key(&mut core, ELSEWHERE, later);
}

#[test]
fn only_a_read_that_names_a_guild_shows_that_the_guild_key_is_for_this_guild() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    guild_read_refused(&mut core, OUTSIDE, now);
    asks_for_steve(&mut core, now);
    let steve = super::auto_ranks::profile(STEVE, 20_000);
    core.handle(fetched(profiles(STEVE), &steve), now);
    shows_guild_key(&mut core, ELSEWHERE, now);
    core.handle(Event::CheckKey, now);
    let accepted = r#"{"success":true}"#;
    core.handle(fetched(Fetch::GuildKeyCheck, accepted), now);
    shows_guild_key(&mut core, ELSEWHERE, now);

    let guild = Fetch::Guild(BRIDGE_ACCOUNT);
    let later = now + Duration::from_secs(300);
    let no_guild = fetched(guild.clone(), r#"{"success":true,"guild":null}"#);
    guild_read_ends(&mut core, no_guild, later);
    shows_guild_key(&mut core, ELSEWHERE, later);
    let expired = later + Duration::from_secs(3600);
    let named = fetched(guild, &guild_with(&[(STEVE, 0)]));
    guild_read_ends(&mut core, named, expired);
    shows_guild_key(&mut core, "working", expired);
}

#[test]
fn a_rejected_guild_key_shows_as_rejected_also_after_it_was_for_another_guild() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    guild_read_refused(&mut core, OUTSIDE, now);
    asks_for_steve(&mut core, now);
    core.handle(refused(profiles(STEVE), INVALID), now);
    shows_guild_key(&mut core, "rejected by Hypixel", now);
}

fn account_leaves(core: &mut Core, now: Instant) {
    let left = core.handle(line("You left the guild!"), now);
    assert!(is_outside_guild(&left), "{left:?}");
}

// The bridge missed the leave, and Hypixel refuses the next member list.
fn list_refused(core: &mut Core, now: Instant) {
    let reply = "You must be in a guild to use this command!";
    core.handle(line(reply), now);
    let later = now + Duration::from_secs(1);
    sends_over_time(core, Vec::new(), later);
    let listed = core.handle(line(reply), later);
    assert!(is_outside_guild(&listed), "{listed:?}");
}

fn is_outside_guild(actions: &[Action]) -> bool {
    actions.contains(&Action::SetAccountState(AccountState::OutsideGuild))
}

#[test]
fn a_guild_read_refused_while_the_account_is_outside_a_guild_says_nothing_about_the_key() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    core.handle(top_week(), now);
    account_leaves(&mut core, now);
    let guild = Fetch::Guild(BRIDGE_ACCOUNT);
    let ended = core.handle(refused(guild.clone(), OUTSIDE), now);
    assert_eq!(alerts(&ended), Vec::<&Action>::new());
    assert!(ended.contains(&logged(guild, OUTSIDE)), "{ended:?}");
    shows_guild_key(&mut core, "working", now);
}

#[test]
fn a_leave_of_the_account_ends_the_state_of_a_guild_key_of_another_guild() {
    for leaves in [account_leaves, list_refused] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        guild_read_refused(&mut core, OUTSIDE, now);
        shows_guild_key(&mut core, ELSEWHERE, now);
        leaves(&mut core, now);
        let later = now + Duration::from_secs(300);
        shows_guild_key(&mut core, "working", later);
        // In the next guild, the key can be wrong again.
        sends_over_time(&mut core, Vec::new(), later);
        feed(&mut core, four_members(), later + Duration::from_secs(6));
        let back = later + Duration::from_secs(60);
        shows_guild_key(&mut core, "working", back);
        let refused = guild_read_refused(&mut core, OUTSIDE, back);
        assert_eq!(alerts(&refused), [&elsewhere_alert(363)]);
    }
}

#[test]
fn a_guild_read_refused_for_another_cause_leaves_the_guild_key_working() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let ended = guild_read_refused(&mut core, CLOSED, now);
    assert_eq!(alerts(&ended), Vec::<&Action>::new());
    shows_guild_key(&mut core, "working", now);
}

#[test]
fn a_rate_limit_or_an_outage_never_moves_a_request_to_the_other_key() {
    for status in [429, 500] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        asks_for_steve(&mut core, now);
        let failed = fetched_with_limit(profiles(STEVE), status, "{}", None);
        assert_eq!(sent(&core.handle(failed, now)), [], "{status}");
    }
}

#[test]
fn a_refused_key_alerts_once_and_the_alert_names_the_key() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    for (player, uuid, key, name, users) in [
        ("Steve", STEVE, GUILD, "Guild key", [1, 2]),
        ("PolarBlunk", POLARBLUNK, APPLICATION, "API key", [3, 4]),
    ] {
        for (user, expected) in users.into_iter().zip([1, 0]) {
            // The pause of the key ends between two lookups.
            let at = now + Duration::from_secs(user * 300);
            let ask = prefix_from(user, &format!("!level {player}"));
            assert_eq!(sent(&core.handle(ask, at)), [(profiles(uuid), key)]);
            let ended = core.handle(refused(profiles(uuid), INVALID), at);
            assert_eq!(sent(&ended), []);
            let at = at.duration_since(now).as_secs();
            let alert = key_alert(name, 3 + at);
            assert_eq!(alerts(&ended), vec![&alert; expected], "{name}");
        }
    }
}

#[test]
fn each_key_that_is_set_is_checked_at_the_start_and_shows_its_own_state() {
    let both = [
        (Fetch::KeyCheck, APPLICATION),
        (Fetch::GuildKeyCheck, GUILD),
    ];
    for (application, guild) in [(true, true), (false, true), (true, false), (false, false)] {
        let mut core = core_from(keys(application, guild));
        let checks = core.handle(Event::CheckKey, Instant::now());
        let set = [application, guild];
        let expected: Vec<_> = (both.iter().zip(set))
            .filter_map(|(check, set)| set.then_some(check.clone()))
            .collect();
        assert_eq!(sent(&checks), expected);
    }
    let accepted = |fetch| fetched(fetch, r#"{"success":true}"#);
    let working = "Guild key: **working**";
    let rejected = "Guild key: **rejected by Hypixel**";
    for (answer, state) in [
        (accepted(Fetch::GuildKeyCheck), working),
        (refused(Fetch::GuildKeyCheck, INVALID), rejected),
        // Hypixel knows the key, so it is no problem of the key.
        (refused(Fetch::GuildKeyCheck, CLOSED), working),
        (refused(Fetch::GuildKeyCheck, OUTSIDE), working),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        core.handle(Event::CheckKey, now);
        core.handle(answer, now);
        let page = bridge_page(&mut core, now);
        assert!(page.contains(state), "{page}");
        assert!(
            page.contains("API key: **set, checking it with Hypixel**"),
            "{page}"
        );
    }
}

#[test]
fn opening_the_panel_checks_only_the_key_without_a_state() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    core.handle(Event::CheckKey, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let failed = fetched_with_limit(Fetch::GuildKeyCheck, 500, "", None);
    core.handle(failed, now);
    let opened = core.handle(
        super::panel::member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert_eq!(sent(&opened), [(Fetch::GuildKeyCheck, GUILD)]);
}

#[test]
fn the_overview_shows_each_key_that_is_set() {
    let checking = "set, checking it with Hypixel";
    for (application, guild, shown) in [
        (
            true,
            true,
            format!("API key: {checking} · Guild key: {checking}"),
        ),
        (true, false, format!("API key: {checking}")),
        (false, true, format!("Guild key: {checking}")),
        (false, false, "Hypixel key: not set".into()),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(application, guild));
        let overview = text(&open(&mut core, now));
        let summary = format!("-# Account: **TIDEWATERRRRRRRR** · {shown}\n");
        assert!(overview.contains(&summary), "{overview}");
    }
}

#[test]
fn the_bridge_page_asks_for_a_guild_key_only_beside_an_application_key() {
    for (application, guild, asks) in [
        (true, false, true),
        (true, true, false),
        (false, true, false),
        (false, false, false),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(application, guild));
        let page = bridge_page(&mut core, now);
        let line = "-# Hypixel asks the guild owner to make a Guild key for the guild.";
        assert_eq!(page.contains(line), asks, "{page}");
        for (label, set) in [("API key", application), ("Guild key", guild)] {
            let not_set = page.contains(&format!("{label}: **not set**"));
            assert_eq!(not_set, !set, "{page}");
        }
    }
}

// The API key reads a player who left. Without it, the answer from before counts on.
#[test]
fn a_link_retry_refused_as_outside_the_guild_takes_the_other_key_or_the_kept_profile() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let link_as = |username: &str| {
        let mut event = link_slash(7, "t1", &["Steve"]);
        if let Event::SlashCommand(slash) = &mut event {
            slash.author.username = username.into();
        }
        event
    };
    let player = Fetch::Player(STEVE);
    let names_bob = r#"{"success":true,"player":{"socialMedia":{"links":{"DISCORD":"bob"}}}}"#;
    core.handle(link_as("alice"), now);
    core.handle(fetched(player.clone(), names_bob), now);
    let later = now + Duration::from_secs(300);
    let retry = core.handle(link_as("alice"), later);
    assert_eq!(sent(&retry), [(player.clone(), GUILD)]);
    let other_key = core.handle(refused(player.clone(), OUTSIDE), later);
    assert_eq!(sent(&other_key), [(player.clone(), APPLICATION)]);

    let (mut core, now) = steve_in_the_guild(keys(false, true));
    core.handle(link_as("alice"), now);
    core.handle(fetched(player.clone(), names_bob), now);
    let later = now + Duration::from_secs(300);
    core.handle(link_as("alice"), later);
    let ended = core.handle(refused(player, OUTSIDE), later);
    let text = format!("{ended:?}");
    assert!(text.contains("names another Discord account"), "{text}");
    assert_eq!(sent(&ended), []);
    let linked = core.handle(link_as("bob"), later + Duration::from_secs(3));
    assert_eq!(sent(&linked), []);
    assert!(format!("{linked:?}").contains("You are now linked to **Steve**"));
}
