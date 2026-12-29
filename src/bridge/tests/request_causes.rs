// The log line of each request that carries a Hypixel key: what asked for it, and who.
use super::accounts::link_slash;
use super::auto_rank_runs::logged_in;
use super::auto_ranks::{guild, profile, rule};
use super::fun::steve_types;
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, steve_in_the_guild, top_week};
use super::join_reads::{World, auto_link, known};
use super::join_requests::polarblunk_request;
use super::lookups::{MOJANG_POLARBLUNK, prefix_from, profiles, uuid};
use super::next_rank_promotions::check;
use super::next_ranks::{asked, member_start, start};
use super::old_name_bridge::{Bridge, TOO_OLD, kept};
use super::panel::{PANEL, member_press};
use super::player_links::{directory_knows, id, link, press, uuid_for};
use super::purge::stay;
use super::seen::{HIDDEN, OFFLINE, PLAYER, STATUS, directory};
use super::waitlist::open_waitlist;
use super::*;

// The request, its key, the cause, and who asked.
pub(super) type Line = (&'static str, HypixelKey, &'static str, Option<Person>);

pub(super) fn lines(actions: &[Action]) -> Vec<Line> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::LogKeyRequest(KeyRequest { kind, key, cause }) => {
                Some((*kind, *key, cause.name(), cause.asked_by()))
            }
            _ => None,
        })
        .collect()
}

// The action of the line.
pub(super) fn logged(kind: &'static str, key: HypixelKey, cause: Cause) -> Action {
    Action::LogKeyRequest(KeyRequest { kind, key, cause })
}

pub(super) fn member(member: u64) -> Option<Person> {
    Some(Person::Discord(id(member)))
}

pub(super) fn player(name: &str) -> Option<Person> {
    Some(Person::Game(named_player(name)))
}

pub(super) fn named_player(name: &str) -> NamedPlayer {
    NamedPlayer {
        uuid: Some(uuid_for(name)),
        name: Some(name.into()),
    }
}

// Somebody asks for the level of PolarBlunk. Mojang names the player first, and Hypixel refuses the
// Guild key, so the request goes again with the API key.
pub(crate) fn level_of_polarblunk(in_the_game: bool) -> (Core, Instant, [Event; 3]) {
    let (core, now) = ready_core_with((keys(true, true), knows_steve()));
    let asks = if in_the_game {
        steve_types("!level PolarBlunk")
    } else {
        prefix_from(9, "!level PolarBlunk")
    };
    let named = fetched(uuid("polarblunk"), MOJANG_POLARBLUNK);
    let refused = refused(profiles(POLARBLUNK), OUTSIDE);
    (core, now, [asks, named, refused])
}

// The event, from this Discord user.
fn by(user: u64, mut event: Event) -> Event {
    match &mut event {
        Event::Press(press) => press.user = id(user),
        Event::SlashCommand(slash) => slash.user = id(user),
        other => panic!("{other:?}"),
    }
    event
}

pub(super) fn admin_opens(user: u64, area: &str) -> Event {
    let open = format!("open:{area}");
    by(user, member_press(&open, &[], &[ADMIN_ROLE], false, "t1"))
}

pub(super) fn admin_presses(user: u64, control: &str, values: &[&str]) -> Event {
    let control = format!("cfg:{PANEL}:{control}");
    by(
        user,
        member_press(&control, values, &[ADMIN_ROLE], false, "b1"),
    )
}

#[test]
fn a_command_logs_its_main_name_and_who_ran_it() {
    for (asks, expected) in [
        (
            steve_types("!level PolarBlunk"),
            ("profiles", APPLICATION, "level", player("Steve")),
        ),
        (
            steve_types("!lvl PolarBlunk"),
            ("profiles", APPLICATION, "level", player("Steve")),
        ),
        (
            prefix_from(9, "!cata Steve"),
            ("profiles", GUILD, "catacombs", member(9)),
        ),
        (
            link_slash(9, "t1", &["PolarBlunk"]),
            ("player", APPLICATION, "link", member(9)),
        ),
        (top_week(), ("guild", GUILD, "top week", member(7))),
    ] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        let label = format!("{asks:?}");
        assert_eq!(lines(&core.handle(asks, now)), [expected], "{label}");
    }
}

#[test]
fn both_requests_of_seen_name_the_command() {
    let (mut core, now) = settled_core_with(directory());
    let asked = core.handle(prefix_from(9, "!seen Steve"), now);
    assert_eq!(
        lines(&asked),
        [("online_status", APPLICATION, "seen", member(9))]
    );
    let offline = core.handle(fetched(STATUS, OFFLINE), now);
    assert_eq!(
        lines(&offline),
        [("player", APPLICATION, "seen", member(9))]
    );
    assert_eq!(lines(&core.handle(fetched(PLAYER, HIDDEN), now)), []);
}

#[test]
fn both_requests_of_networth_name_the_command() {
    let mut world = super::networth::World::new();
    let (actions, _) = world.run(steve_types("!networth PolarBlunk"), world.start);
    assert_eq!(
        lines(&actions),
        [
            ("profiles", APPLICATION, "networth", player("Steve")),
            ("museum", APPLICATION, "networth", player("Steve")),
        ]
    );
}

fn alexs(fetch: &Fetch) -> Event {
    let body = match fetch {
        Fetch::Profiles(uuid) => profile(*uuid, 20_000),
        _ => guild(),
    };
    fetched(fetch.clone(), &body)
}

#[test]
fn the_next_rank_of_the_command_and_of_the_button_has_the_name_of_the_command() {
    let rules = || {
        let (settings, kept) = start(vec![
            member_start(),
            rule("Elite", Some(1), None, Some(201)),
        ]);
        let links = vec![link(7, "Alex")];
        (settings, Kept { links, ..kept })
    };
    for (asks, user) in [
        (asked("Alex"), 9),
        (by(7, press("link-message:rank", 7)), 7),
    ] {
        let (mut core, now, _) = logged_in(rules());
        let actions = check(&mut core, by(user, asks), &alexs, now);
        assert_eq!(
            lines(&actions),
            [
                ("profiles", APPLICATION, "nextrank", member(user)),
                ("guild", APPLICATION, "nextrank", member(user)),
            ]
        );
    }
}

#[test]
fn the_form_of_the_link_button_has_the_name_of_the_link_command() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let form = Event::Press(Press {
        kind: PressKind::Form,
        user: id(9),
        values: vec!["PolarBlunk".into()],
        ..control_press(interaction("f1"), "link-message:name")
    });
    assert_eq!(
        lines(&core.handle(form, now)),
        [("player", APPLICATION, "link", member(9))]
    );
}

#[test]
fn a_press_of_join_on_the_waitlist_names_the_member() {
    let (settings, kept) = open_waitlist();
    let (mut core, now) = connected_core_with((settings.with_min_level(200), kept));
    let pressed = core.handle(press("waitlist:join", 8), now);
    assert_eq!(
        lines(&pressed),
        [("profiles", APPLICATION, "waitlist", member(8))]
    );
}

#[test]
fn a_join_request_names_the_player_who_wants_to_join() {
    let (mut core, now) = connected_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    });
    assert_eq!(
        lines(&core.handle(polarblunk_request(), now)),
        [(
            "profiles",
            APPLICATION,
            "join request",
            player("PolarBlunk")
        )]
    );
}

#[test]
fn a_join_with_auto_link_on_names_the_player_who_joined() {
    let mut world = World::new((auto_link(), known()));
    assert_eq!(
        lines(&world.joins("Steve")),
        [("player", APPLICATION, "guild join", player("Steve"))]
    );
}

#[test]
fn a_role_sync_names_nobody() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge.list_with_old_names(&["OldSteve"]);
    assert_eq!(
        lines(&bridge.actions),
        [("guild", APPLICATION, "role sync", None)]
    );
}

#[test]
fn a_key_check_names_the_staff_member_and_nobody_at_the_start() {
    for (asks, staff) in [
        (Event::CheckKey, None),
        (admin_opens(8, "overview"), member(8)),
    ] {
        let (mut core, now) = ready_core_with(keys(true, true));
        assert_eq!(
            lines(&core.handle(asks, now)),
            [
                ("key_check", APPLICATION, "key check", staff.clone()),
                ("guild_key_check", GUILD, "key check", staff),
            ]
        );
    }
}

// Member 7 opens the panel, and others do the rest.
#[test]
fn a_page_of_the_panel_names_who_pressed_and_not_who_opened_the_panel() {
    let steve = STEVE.to_string();
    let picked = [steve.as_str()];
    let on = settings().with_auto_ranks(true);
    for (page, settings, control, values, request, cause) in [
        (
            "overview",
            stay(Some(30), Some(10_000)),
            "area:purge",
            vec![],
            "guild",
            "purge",
        ),
        (
            "overview",
            on,
            "area:auto_ranks",
            vec![],
            "guild",
            "automatic ranks",
        ),
        (
            "roles",
            settings(),
            "area:rank_roles",
            vec![],
            "guild",
            "rank roles",
        ),
        (
            "overview",
            settings(),
            "area:permissions",
            vec![],
            "guild",
            "command permissions",
        ),
        (
            "members",
            settings(),
            "members:card",
            picked.to_vec(),
            "guild",
            "member card",
        ),
        (
            "link_members",
            settings(),
            "link_members:pick",
            picked.to_vec(),
            "player",
            "link members",
        ),
    ] {
        let (mut core, now) = steve_in_the_guild(settings);
        let opened = core.handle(admin_opens(7, "overview"), now);
        assert_eq!(
            lines(&opened),
            [("key_check", APPLICATION, "key check", member(7))]
        );
        let shown = core.handle(admin_presses(8, &format!("area:{page}"), &[]), now);
        assert_eq!(lines(&shown), [], "{page}");
        let pressed = core.handle(admin_presses(9, control, &values), now);
        assert_eq!(lines(&pressed), [(request, APPLICATION, cause, member(9))]);
    }
}

#[test]
fn a_page_that_a_command_opens_names_who_ran_it() {
    for (area, cause) in [
        ("purge", "purge"),
        ("auto_ranks", "automatic ranks"),
        ("rank_roles", "rank roles"),
        ("permissions", "command permissions"),
    ] {
        let (mut core, now) = steve_in_the_guild(settings());
        let opened = core.handle(admin_opens(8, area), now);
        let expected = [
            ("key_check", APPLICATION, "key check", member(8)),
            ("guild", APPLICATION, cause, member(8)),
        ];
        let mut shown = lines(&opened);
        shown.sort_by_key(|(request, ..)| std::cmp::Reverse(*request));
        assert_eq!(shown, expected);
    }
}

#[test]
fn a_kept_answer_and_a_request_without_a_key_log_nothing() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let asks = |core: &mut Core, user| core.handle(prefix_from(user, "!level Steve"), now);
    assert_eq!(
        lines(&asks(&mut core, 1)),
        [("profiles", GUILD, "level", member(1))]
    );
    core.handle(fetched(profiles(STEVE), &profile(STEVE, 20_000)), now);
    assert_eq!(lines(&asks(&mut core, 2)), []);
    let unknown = core.handle(prefix_from(3, "!level Notch"), now);
    assert!(
        unknown.contains(&Action::Fetch(uuid("notch"))),
        "{unknown:?}"
    );
    assert_eq!(lines(&unknown), []);
}
