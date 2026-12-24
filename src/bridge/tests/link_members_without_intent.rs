use super::auto_links::{directory_knows, found, found_on, link, named, uuid_for};
use super::link_members::{
    Guild, INTRO, admin_opens, answer_profiles, each_source, guild_core, press, server_member,
    shown,
};
use super::panel::{PANEL, member_press, panel_of, rows, text};
use super::*;

const NAMES_OFF: &str = "> ⚠️ **Name matches are off** until the bot has the Server Members \
    intent. Turn it on under Bot in the Discord Developer Portal.";

fn searches(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::FindMember { server, username } => {
                assert_eq!(*server, Some(SERVER));
                Some(username.clone())
            }
            _ => None,
        })
        .collect()
}

fn no_intent(core: &mut Core, now: Instant) -> Vec<String> {
    searches(&core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::NoIntent,
        },
        now,
    ))
}

fn failed(username: &str) -> Event {
    Event::MemberFound {
        server: None,
        username: username.into(),
        search: MemberSearch::Failed,
    }
}

// Every profile is read before Discord says that the intent is missing, so the answer starts
// the searches. Returns the first ones.
fn opened(guild: &Guild) -> (Core, Instant, Vec<String>) {
    let (mut core, now) = guild_core(guild);
    let opened = admin_opens(&mut core, now);
    answer_profiles(&mut core, opened, guild, now);
    let first = no_intent(&mut core, now);
    (core, now, first)
}

fn list(core: &mut Core, now: Instant) -> String {
    text(&shown(core, "list", &[], now))
}

#[test]
fn a_member_whom_the_profile_names_is_suggested_and_a_same_name_is_not() {
    let (mut core, now, first) = opened(&each_source());
    assert_eq!(first, ["lantern.moth"]);
    let waiting = list(&mut core, now);
    assert!(
        waiting.contains("-# Looking for their Discord accounts… 0 of 2"),
        "{waiting}"
    );
    let next = core.handle(found("lantern.moth", Some(101)), now);
    assert_eq!(searches(&next), ["quillwrites"]);
    let last = core.handle(found("quillwrites", None), now);
    assert_eq!(searches(&last), [""; 0]);
    let page = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&page),
        format!(
            "{INTRO}\n\
             {NAMES_OFF}\n\
             **5 members aren't linked** · 1 suggestion\n\
             Fern\\_Glade · no suggestion\n\
             Lanternmoth → <@101> · Hypixel profile\n\
             Mossy · no suggestion\n\
             Pebble\\_Miner · no suggestion\n\
             Quill · no suggestion"
        )
    );
    assert_eq!(rows(&page)[0], ["Review 5 members", "Link 1 suggested"]);
}

// Found for Wren, and a match by name for Bramble.
#[test]
fn a_found_member_is_no_name_match_for_another_player() {
    let (mut core, now, first) = opened(&Guild {
        players: &["Bramble", "Wren"],
        profiles: &[("Wren", "bramble")],
        server: Vec::new(),
        roles: Vec::new(),
    });
    assert_eq!(first, ["bramble"]);
    core.handle(found("bramble", Some(106)), now);
    let page = list(&mut core, now);
    assert!(
        page.ends_with("Bramble · no suggestion\nWren → <@106> · Hypixel profile"),
        "{page}"
    );
}

#[test]
fn the_review_shows_the_member_that_the_search_found() {
    let (mut core, now, _) = opened(&each_source());
    let member = server_member(101, "lantern.moth", Some("Lantern"), Some("Moth"));
    core.handle(
        Event::MemberFound {
            server: None,
            username: "lantern.moth".into(),
            search: MemberSearch::Member(member),
        },
        now,
    );
    let uuid = uuid_for("Lanternmoth");
    let card = text(&shown(&mut core, "pick", &[uuid.as_str()], now));
    assert!(
        card.contains(
            "Suggested: **Moth** · @lantern.moth\n\
             -# Their Hypixel profile names this Discord account."
        ),
        "{card}"
    );
    let linked = press(&mut core, "link", &[], now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![
            link(109, "OldFern"),
            link(101, "Lanternmoth")
        ]))),
        "{linked:?}"
    );
}

#[test]
fn two_players_who_name_one_account_cost_one_search_and_a_linked_account_is_not_suggested() {
    let (mut core, now, first) = opened(&Guild {
        players: &["Bramble", "Quill", "Wren"],
        profiles: &[
            ("Bramble", "shared"),
            ("Quill", "fernglade"),
            ("Wren", "Shared"),
        ],
        server: Vec::new(),
        roles: Vec::new(),
    });
    assert_eq!(first, ["shared"]);
    let next = core.handle(found("shared", Some(108)), now);
    assert_eq!(searches(&next), ["fernglade"]);
    core.handle(found("fernglade", Some(109)), now);
    let page = shown(&mut core, "list", &[], now);
    let shown = text(&page);
    assert!(
        shown.ends_with(
            "Bramble → <@108> · Hypixel profile · also suggested for another member\n\
             Quill · no suggestion\n\
             Wren → <@108> · Hypixel profile · also suggested for another member"
        ),
        "{shown}"
    );
    assert_eq!(rows(&page)[0], ["Review 3 members", "Link 0 suggested"]);
}

#[test]
fn a_profile_read_after_the_missing_intent_starts_its_search() {
    let guild = Guild {
        players: &["Lanternmoth"],
        ..each_source()
    };
    let (mut core, now) = guild_core(&guild);
    admin_opens(&mut core, now);
    assert_eq!(no_intent(&mut core, now), [""; 0]);
    let read = core.handle(
        fetched(
            Fetch::Player(uuid_for("Lanternmoth")),
            &named(Some("lantern.moth")),
        ),
        now,
    );
    assert_eq!(searches(&read), ["lantern.moth"]);
}

#[test]
fn a_name_that_no_account_can_have_is_not_searched() {
    let (_, _, first) = opened(&Guild {
        players: &["Quill"],
        profiles: &[("Quill", "Quill Writes!")],
        server: Vec::new(),
        roles: Vec::new(),
    });
    assert_eq!(first, [""; 0]);
}

#[test]
fn with_the_intent_no_search_goes_out() {
    let guild = Guild {
        players: &["Lanternmoth"],
        ..each_source()
    };
    let (mut core, now) = guild_core(&guild);
    admin_opens(&mut core, now);
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    );
    let profile = named(Some("lantern.moth"));
    let read = core.handle(
        fetched(Fetch::Player(uuid_for("Lanternmoth")), &profile),
        now,
    );
    assert_eq!(searches(&read), [""; 0]);
}

#[test]
fn opening_the_page_again_searches_again_only_after_an_hour() {
    let guild = each_source();
    let (mut core, now, _) = opened(&guild);
    core.handle(found("lantern.moth", Some(101)), now);
    core.handle(found("quillwrites", None), now);
    let soon = now + Duration::from_secs(3599);
    assert_eq!(searches(&admin_opens(&mut core, soon)), [""; 0]);
    assert_eq!(no_intent(&mut core, soon), [""; 0]);
    let page = list(&mut core, soon);
    assert!(
        page.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{page}"
    );
    let later = now + Duration::from_secs(3600);
    admin_opens(&mut core, later);
    assert_eq!(no_intent(&mut core, later), ["lantern.moth"]);
}

#[test]
fn opening_the_page_during_a_search_does_not_send_it_twice() {
    let (mut core, now, first) = opened(&each_source());
    assert_eq!(first, ["lantern.moth"]);
    admin_opens(&mut core, now);
    assert_eq!(no_intent(&mut core, now), [""; 0]);
}

#[test]
fn a_failed_search_shows_as_failed_and_waits_before_the_next_try() {
    let (mut core, now, _) = opened(&each_source());
    let after = core.handle(failed("lantern.moth"), now);
    assert_eq!(searches(&after), [""; 0]);
    let page = list(&mut core, now);
    assert!(
        page.contains(
            "Fern\\_Glade · no suggestion\n\
             Lanternmoth · Discord didn't answer\n\
             Mossy · no suggestion\n\
             Pebble\\_Miner · no suggestion\n\
             Quill · Discord didn't answer\n\
             Open the page again in a few minutes to look for their Discord accounts."
        ),
        "{page}"
    );
    let uuid = uuid_for("Lanternmoth");
    let card = text(&shown(&mut core, "pick", &[uuid.as_str()], now));
    assert!(
        card.contains(
            "Discord didn't answer the search for their account. Pick their Discord member, or \
             skip."
        ),
        "{card}"
    );
    let soon = now + Duration::from_secs(299);
    admin_opens(&mut core, soon);
    assert_eq!(no_intent(&mut core, soon), [""; 0]);
    let later = now + Duration::from_secs(300);
    admin_opens(&mut core, later);
    assert_eq!(no_intent(&mut core, later), ["lantern.moth"]);
    core.handle(found("lantern.moth", Some(101)), later);
    let page = list(&mut core, later);
    assert!(
        page.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{page}"
    );
}

// Auto-link and the page want the same account from one profile read.
#[test]
fn auto_link_and_the_page_share_one_search() {
    let (mut core, now) = connected_core_with((
        settings().with_auto_link(true),
        Kept {
            player_names: directory_knows(&["Lanternmoth"]),
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    super::members_page::feed(
        &mut core,
        super::link_members::guild_list(&["Lanternmoth"]),
        now,
    );
    admin_opens(&mut core, now);
    no_intent(&mut core, now);
    let read = core.handle(
        fetched(
            Fetch::Player(uuid_for("Lanternmoth")),
            &named(Some("lantern.moth")),
        ),
        now,
    );
    assert_eq!(searches(&read), ["lantern.moth"]);
    let linked = core.handle(found("lantern.moth", Some(101)), now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![link(101, "Lanternmoth")]))),
        "{linked:?}"
    );
    let page = panel_of(&press(&mut core, "list", &[], now)).clone();
    assert!(
        text(&page).contains("Every guild member is linked."),
        "{page:?}"
    );
}

// Auto-link searches for Lanternmoth's account, and then an admin opens the page and Quill's
// profile is read. Returns the searches after that read.
fn opened_during_an_auto_link_search() -> (Core, Instant, Vec<String>) {
    let (mut core, now) = connected_core_with((
        settings().with_auto_link(true),
        Kept {
            player_names: directory_knows(&["Lanternmoth", "Quill"]),
            bridge_server: Some(SERVER),
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let guild = super::link_members::guild_list(&["Lanternmoth", "Quill"]);
    super::members_page::feed(&mut core, guild, now);
    let own = profile_read(&mut core, "Lanternmoth", "lantern.moth", now);
    assert_eq!(searches(&own), ["lantern.moth"]);
    admin_opens(&mut core, now);
    assert_eq!(no_intent(&mut core, now), [""; 0]);
    let next = profile_read(&mut core, "Quill", "quillwrites", now);
    (core, now, searches(&next))
}

fn profile_read(core: &mut Core, player: &str, account: &str, now: Instant) -> Vec<Action> {
    let read = fetched(Fetch::Player(uuid_for(player)), &named(Some(account)));
    core.handle(read, now)
}

#[test]
fn the_page_keeps_an_answer_that_only_auto_link_asked_for() {
    let (mut core, now, beside) = opened_during_an_auto_link_search();
    assert_eq!(beside, ["quillwrites"]);
    let answered = core.handle(found("lantern.moth", None), now);
    assert_eq!(searches(&answered), [""; 0]);
    let page = list(&mut core, now);
    assert!(page.contains("accounts… 1 of 2"), "{page}");
    // Auto-link now checks Quill, and waits for the search of the page.
    let shared = profile_read(&mut core, "Quill", "quillwrites", now);
    assert_eq!(searches(&shared), [""; 0]);
    let linked = core.handle(found("quillwrites", Some(102)), now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![link(102, "Quill")]))),
        "{linked:?}"
    );
}

#[test]
fn a_failed_search_of_auto_link_pauses_the_page_and_not_auto_link() {
    let (mut core, now, _) = opened_during_an_auto_link_search();
    core.handle(found("quillwrites", None), now);
    let after = core.handle(failed("lantern.moth"), now);
    assert_eq!(searches(&after), [""; 0]);
    let page = list(&mut core, now);
    assert!(
        page.contains("Lanternmoth · Discord didn't answer"),
        "{page}"
    );
    let own = profile_read(&mut core, "Quill", "quillwrites", now);
    assert_eq!(searches(&own), ["quillwrites"]);
}

#[test]
fn an_answer_that_comes_after_the_removal_from_the_server_does_not_count() {
    let (mut core, now, _) = opened(&each_source());
    core.handle(Event::RemovedFromServer(SERVER), now);
    let answered = core.handle(found("lantern.moth", Some(101)), now);
    assert_eq!(searches(&answered), [""; 0]);
    core.handle(bot_access(BotAccess::default()), now);
    admin_opens(&mut core, now);
    assert_eq!(no_intent(&mut core, now), ["lantern.moth"]);
}

fn on_the_other_server(mut event: Event) -> Event {
    match &mut event {
        Event::SlashCommand(command) => command.server = Some(OTHER_SERVER),
        Event::Press(press) => press.server = Some(OTHER_SERVER),
        _ => {}
    }
    event
}

fn press_on_the_other_server(
    core: &mut Core,
    action: &str,
    values: &[&str],
    now: Instant,
) -> Vec<Action> {
    let control = format!("cfg:{PANEL}:link_members:{action}");
    let press = member_press(&control, values, &[], true, "b1");
    core.handle(on_the_other_server(press), now)
}

// The bot leaves the bridge's server, and an admin opens the page on another one, where the bot
// lacks the intent too.
fn opened_on_another_server(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::RemovedFromServer(SERVER), now);
    core.handle(super::discord_servers::manager_on(OTHER_SERVER, "t2"), now);
    core.handle(
        on_the_other_server(member_press("open:link_members", &[], &[], true, "t3")),
        now,
    );
    core.handle(
        Event::ServerMembers {
            server: Some(OTHER_SERVER),
            read: ServerMemberRead::NoIntent,
        },
        now,
    )
}

fn find_on_the_other_server(username: &str) -> Action {
    Action::FindMember {
        server: Some(OTHER_SERVER),
        username: username.into(),
    }
}

// The found members are of the old server.
#[test]
fn another_server_starts_the_searches_over() {
    let (mut core, now, _) = opened(&each_source());
    core.handle(found("lantern.moth", Some(101)), now);
    let first = opened_on_another_server(&mut core, now);
    assert!(
        first.contains(&find_on_the_other_server("lantern.moth")),
        "{first:?}"
    );
}

#[test]
fn an_answer_from_the_old_server_does_not_count_on_the_new_one() {
    let (mut core, now, first) = opened(&each_source());
    assert_eq!(first, ["lantern.moth"]);
    opened_on_another_server(&mut core, now);
    let late = found_on(Some(SERVER), "lantern.moth", Some(101));
    assert_eq!(core.handle(late, now), []);
    let answer = found_on(Some(OTHER_SERVER), "lantern.moth", Some(102));
    let next = core.handle(answer, now);
    assert!(
        next.contains(&find_on_the_other_server("quillwrites")),
        "{next:?}"
    );
    let uuid = uuid_for("Lanternmoth");
    press_on_the_other_server(&mut core, "pick", &[uuid.as_str()], now);
    let linked = press_on_the_other_server(&mut core, "link", &[], now);
    assert!(
        linked.contains(&Action::Save(Part::Links(vec![
            link(109, "OldFern"),
            link(102, "Lanternmoth")
        ]))),
        "{linked:?}"
    );
}

// Auto-link searched on the old server, so the page searches on the new one itself.
#[test]
fn an_answer_that_auto_link_waited_for_on_the_old_server_links_and_suggests_nobody() {
    let (mut core, now) = connected_core_with((
        settings().with_auto_link(true),
        Kept {
            player_names: directory_knows(&["Lanternmoth"]),
            bridge_server: Some(SERVER),
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let list = || super::link_members::guild_list(&["Lanternmoth"]);
    super::members_page::feed(&mut core, list(), now);
    let profile = fetched(
        Fetch::Player(uuid_for("Lanternmoth")),
        &named(Some("lantern.moth")),
    );
    let read = core.handle(profile, now);
    assert_eq!(searches(&read), ["lantern.moth"]);
    let first = opened_on_another_server(&mut core, now);
    assert!(
        first.contains(&find_on_the_other_server("lantern.moth")),
        "{first:?}"
    );
    let late = found_on(Some(SERVER), "lantern.moth", Some(101));
    assert_eq!(core.handle(late, now), []);
    let page = panel_of(&press_on_the_other_server(&mut core, "list", &[], now)).clone();
    assert!(
        text(&page).contains("Looking for their Discord accounts… 0 of 1"),
        "{page:?}"
    );
}
