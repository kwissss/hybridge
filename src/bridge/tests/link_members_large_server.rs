// On a server with too many members to read them all, Link members searches for the names of each
// unlinked guild member.
use super::accounts::unlink_slash;
use super::link_members::{
    Guild, INTRO, admin_opens, guild_core, guild_list, pick_everyone, server_member, shown,
};
use super::members_page::feed;
use super::panel::{panel_press, rows, text};
use super::player_links::{found, uuid_for};
use super::*;

fn searches(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::SearchMembers { server, name } => {
                assert_eq!(*server, Some(SERVER));
                Some(name.clone())
            }
            _ => None,
        })
        .collect()
}

fn read(core: &mut Core, read: ServerMemberRead, now: Instant) -> Vec<Action> {
    core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read,
        },
        now,
    )
}

fn searched(name: &str, search: NameSearch) -> Event {
    Event::MembersSearched {
        server: Some(SERVER),
        name: name.into(),
        search,
    }
}

fn answer(name: &str, members: &[ServerMember]) -> Event {
    searched(name, NameSearch::Members(members.to_vec()))
}

fn guild<'a>(players: &'a [&'a str], profiles: &'a [(&'a str, &'a str)]) -> Guild<'a> {
    Guild {
        players,
        profiles,
        server: Vec::new(),
        roles: Vec::new(),
    }
}

// Staff picked every player before Discord says how large the server is, so the answer starts the
// searches. Returns the first one.
fn opened(guild: &Guild) -> (Core, Instant, Vec<String>) {
    let (mut core, now) = guild_core(guild);
    admin_opens(&mut core, now);
    pick_everyone(&mut core, guild, now);
    let first = searches(&read(&mut core, ServerMemberRead::Large, now));
    (core, now, first)
}

// Answers each search in turn with the members that Discord finds for its name, which are none for
// a name without an entry. Returns the names in the order of the searches.
fn answer_all(
    core: &mut Core,
    first: Vec<String>,
    finds: &[(&str, Vec<ServerMember>)],
    now: Instant,
) -> Vec<String> {
    let mut asked = first;
    let mut at = 0;
    while let Some(name) = asked.get(at).cloned() {
        let members = finds.iter().find(|(searched, _)| *searched == name);
        let next = core.handle(answer(&name, members.map_or(&[], |(_, found)| found)), now);
        asked.extend(searches(&next));
        at += 1;
    }
    asked
}

fn list(core: &mut Core, now: Instant) -> String {
    text(&shown(core, "list", &[], now))
}

fn suggested_button(core: &mut Core, now: Instant) -> String {
    rows(&shown(core, "list", &[], now))[0][1].to_string()
}

#[test]
fn the_page_searches_for_both_names_and_suggests_whom_the_searches_found() {
    let (mut core, now, first) = opened(&guild(
        &["Bramble", "Quill", "Wren"],
        &[("Quill", "Quill.Writes#0420"), ("Wren", "Wren")],
    ));
    assert_eq!(first, ["quill.writes"]);
    let waiting = list(&mut core, now);
    assert!(
        waiting.contains("-# Looking for their Discord accounts… 0 of 4"),
        "{waiting}"
    );
    let writer = server_member(102, "quill.writes", None, None);
    let next = searches(&core.handle(answer("quill.writes", std::slice::from_ref(&writer)), now));
    let waiting = list(&mut core, now);
    assert!(
        waiting.contains("-# Looking for their Discord accounts… 1 of 4"),
        "{waiting}"
    );
    let brambles = vec![
        server_member(101, "bramble", None, None),
        server_member(104, "brambleberry", None, None),
    ];
    let finds = [("bramble", brambles), ("quill", vec![writer])];
    let asked = answer_all(&mut core, next, &finds, now);
    assert_eq!(asked, ["wren", "bramble", "quill"]);
    let page = shown(&mut core, "list", &[], now);
    assert_eq!(
        text(&page),
        format!(
            "{INTRO}\n\
             **3 members aren't linked** · 2 suggestions\n\
             Bramble → <@101> · name match\n\
             Quill → <@102> · Hypixel profile\n\
             Wren · no suggestion"
        )
    );
    assert_eq!(page.color, BLURPLE);
    assert_eq!(rows(&page)[0], ["Review 3 members", "Link 1 suggested"]);
}

#[test]
fn no_search_goes_out_after_the_page_is_closed() {
    let another_page = panel_press("area:members", &[], "b1");
    let idle = Duration::from_secs(600);
    let cases = [
        ("open", Event::Tick, Duration::ZERO, &["wren"][..]),
        ("another page", another_page, Duration::ZERO, &[]),
        ("closed panel", Event::Tick, idle, &[]),
    ];
    for (case, event, after, expected) in cases {
        let (mut core, now, first) = opened(&guild(&["Bramble", "Wren"], &[]));
        assert_eq!(first, ["bramble"]);
        let now = now + after;
        let mut sent = core.handle(event, now);
        sent.extend(core.handle(answer("bramble", &[]), now));
        sent.extend(core.handle(Event::Tick, now));
        assert_eq!(searches(&sent), expected, "{case}");
    }
}

#[test]
fn a_member_who_fits_two_players_is_a_conflict_that_link_suggested_leaves_out() {
    let (mut core, now, first) = opened(&guild(&["Quill", "Wren"], &[("Wren", "wren.and.quill")]));
    let member = server_member(108, "wren.and.quill", None, Some("Quill"));
    answer_all(&mut core, first, &[("wren.and.quill", vec![member])], now);
    let page = list(&mut core, now);
    assert!(
        page.ends_with(
            "Quill → <@108> · name match · also suggested for another member\n\
             Wren → <@108> · Hypixel profile · also suggested for another member"
        ),
        "{page}"
    );
    assert_eq!(suggested_button(&mut core, now), "Link 0 suggested");
}

// The nickname changed between the second and the third search.
#[test]
fn a_member_whom_several_searches_found_is_one_candidate_with_the_newest_names() {
    let (mut core, now, first) = opened(&guild(&["Moss", "Mossy"], &[("Mossy", "mossy.stone")]));
    let before = server_member(104, "mossy.stone", None, Some("Moss"));
    let after = server_member(104, "mossy.stone", None, Some("Pebble"));
    let finds = [
        ("mossy.stone", vec![before.clone()]),
        ("moss", vec![before]),
        ("mossy", vec![after]),
    ];
    let asked = answer_all(&mut core, first, &finds, now);
    assert_eq!(asked, ["mossy.stone", "moss", "mossy"]);
    let page = list(&mut core, now);
    assert!(
        page.ends_with("Moss · no suggestion\nMossy → <@104> · Hypixel profile"),
        "{page}"
    );
    assert_eq!(suggested_button(&mut core, now), "Link 1 suggested");
}

#[test]
fn link_suggested_waits_for_every_search_for_the_player() {
    let (mut core, now, first) = opened(&guild(&["Wren"], &[("Wren", "feather")]));
    assert_eq!(first, ["feather"]);
    let page = list(&mut core, now);
    assert!(page.contains("Wren · no suggestion"), "{page}");
    let member = server_member(101, "feather", None, None);
    let next = core.handle(answer("feather", &[member]), now);
    assert_eq!(searches(&next), ["wren"]);
    let page = list(&mut core, now);
    assert!(page.contains("Wren → <@101> · Hypixel profile"), "{page}");
    assert_eq!(suggested_button(&mut core, now), "Link 0 suggested");
    core.handle(answer("wren", &[]), now);
    assert_eq!(suggested_button(&mut core, now), "Link 1 suggested");
}

// The page opened while the bot lacked the intent, and again after staff turned it on.
#[test]
fn an_answer_to_the_search_for_an_account_is_no_answer_to_the_search_for_the_same_name() {
    let guild = guild(&["Wren"], &[("Wren", "wren")]);
    let (mut core, now) = guild_core(&guild);
    admin_opens(&mut core, now);
    pick_everyone(&mut core, &guild, now);
    let first = read(&mut core, ServerMemberRead::NoIntent, now);
    let account = Action::FindMember {
        server: Some(SERVER),
        username: "wren".into(),
    };
    assert!(first.contains(&account), "{first:?}");
    admin_opens(&mut core, now);
    let large = read(&mut core, ServerMemberRead::Large, now);
    assert_eq!(searches(&large), [""; 0], "one search at a time");
    let next = core.handle(found("wren", Some(101)), now);
    assert_eq!(searches(&next), ["wren"]);
    // The answer to a search of the auto-link for the same username.
    let again = core.handle(found("wren", Some(101)), now);
    assert_eq!(searches(&again), [""; 0]);
    let page = list(&mut core, now);
    assert!(
        page.ends_with(
            "Wren · no suggestion\n\
             -# Looking for their Discord accounts… 0 of 1"
        ),
        "{page}"
    );
    let member = server_member(102, "wren", None, None);
    core.handle(answer("wren", &[member]), now);
    let page = list(&mut core, now);
    assert!(page.ends_with("Wren → <@102> · Hypixel profile"), "{page}");
}

#[test]
fn a_removed_link_starts_the_search_for_its_player() {
    let (mut core, now, first) = opened(&guild(&["Wren", "OldFern"], &[]));
    assert_eq!(answer_all(&mut core, first, &[], now), ["wren"]);
    let unlinked = core.handle(unlink_slash(9, "OldFern", &[ADMIN_ROLE]), now);
    assert_eq!(searches(&unlinked), ["oldfern"]);
}

#[test]
fn a_new_name_of_an_unlinked_player_starts_its_search() {
    let (mut core, now, first) = opened(&guild(&["Wren"], &[]));
    assert_eq!(answer_all(&mut core, first, &[], now), ["wren"]);
    let wren = uuid_for("Wren");
    let body = format!(r#"{{"id":"{wren}","name":"Jenny_Wren"}}"#);
    let renamed = core.handle(fetched(Fetch::UuidOfName("jenny_wren".into()), &body), now);
    assert_eq!(searches(&renamed), ["jenny_wren"]);
}

#[test]
fn a_nickname_that_contains_the_name_is_a_name_match_only_for_one_found_member() {
    let one = server_member(104, "harbor_light", None, Some("Mossy (EU)"));
    let other = server_member(105, "rockgarden", None, Some("Mossy | EU"));
    let cases = [
        (vec![one.clone()], "Mossy → <@104> · name match"),
        (vec![one, other], "Mossy · no suggestion"),
    ];
    for (members, row) in cases {
        let (mut core, now, first) = opened(&guild(&["Mossy"], &[]));
        answer_all(&mut core, first, &[("mossy", members)], now);
        let page = list(&mut core, now);
        assert!(page.ends_with(row), "{page}");
        assert_eq!(suggested_button(&mut core, now), "Link 0 suggested");
    }
}

#[test]
fn a_failed_search_keeps_the_candidate_and_waits_before_the_next_try() {
    let (mut core, now, _) = opened(&guild(&["Bramble", "Wren"], &[("Wren", "feather")]));
    let member = server_member(101, "feather", None, None);
    let next = core.handle(answer("feather", &[member]), now);
    assert_eq!(searches(&next), ["bramble"]);
    let after = core.handle(searched("bramble", NameSearch::Failed), now);
    assert_eq!(searches(&after), [""; 0]);
    let page = list(&mut core, now);
    assert!(
        page.ends_with(
            "Bramble · Discord didn't answer\n\
             Wren → <@101> · Hypixel profile\n\
             Open the page again in a few minutes to look for their Discord accounts."
        ),
        "{page}"
    );
    assert_eq!(suggested_button(&mut core, now), "Link 0 suggested");
    let soon = now + Duration::from_secs(299);
    admin_opens(&mut core, soon);
    let paused = read(&mut core, ServerMemberRead::Large, soon);
    assert_eq!(searches(&paused), [""; 0]);
    let later = now + Duration::from_secs(300);
    admin_opens(&mut core, later);
    let again = read(&mut core, ServerMemberRead::Large, later);
    assert_eq!(searches(&again), ["bramble"]);
}

// Another opening of the page reads the guild member list again.
#[test]
fn the_answers_are_kept_for_an_hour_also_after_a_new_member_list() {
    let guild = guild(&["Wren"], &[]);
    let (mut core, now, first) = opened(&guild);
    assert_eq!(answer_all(&mut core, first, &[], now), ["wren"]);
    guild_info_answered(&mut core, now);
    let mut opens = |seconds| {
        let later = now + Duration::from_secs(seconds);
        let mut sent = admin_opens(&mut core, later);
        sent.extend(read(&mut core, ServerMemberRead::Large, later));
        for wait in 1..5 {
            sent.extend(core.handle(Event::Tick, later + Duration::from_secs(wait)));
        }
        let members = Action::SendInGame("g members".into());
        assert!(sent.contains(&members), "{sent:?}");
        let list = guild_list(guild.players);
        sent.extend(feed(&mut core, list, later + Duration::from_secs(5)));
        searches(&sent)
    };
    assert_eq!(opens(1800), [""; 0]);
    assert_eq!(opens(3500), [""; 0]);
    assert_eq!(opens(3600), ["wren"]);
}
