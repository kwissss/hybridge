// The reads of Hypixel profiles on the page Link members, which only a pick in its menu starts.
use super::hypixel_profile_links::link_asks;
use super::link_members::{
    Guild, admin_opens, each_source, guild_core, guild_list, press, server_member, shown,
    unlisted_core,
};
use super::members_page::{feed, fetches};
use super::panel::{panel_of, text};
use super::player_links::{mojang, named, uuid_for};
use super::*;

const NOBODY: [&Fetch; 0] = [];
const READING: &str = "-# Reading their Hypixel profile…";
const NO_ANSWER: &str =
    "The Hypixel API didn't answer. Go back and pick this member again to retry.";

// An admin opens the page, and Discord lists the server members.
fn open_page(core: &mut Core, guild: &Guild, now: Instant) -> Vec<Action> {
    let mut actions = admin_opens(core, now);
    actions.extend(core.handle(
        Event::ServerMembers {
            server: Some(SERVER),
            read: ServerMemberRead::Members(guild.server.clone()),
        },
        now,
    ));
    actions
}

fn opened(guild: &Guild) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = guild_core(guild);
    let actions = open_page(&mut core, guild, now);
    (core, now, actions)
}

fn player(name: &str) -> Fetch {
    Fetch::Player(uuid_for(name))
}

// The players whose profiles the actions read.
fn reads(actions: &[Action]) -> Vec<&Fetch> {
    (fetches(actions).into_iter())
        .filter(|fetch| matches!(fetch, Fetch::Player(_)))
        .collect()
}

fn pick(core: &mut Core, name: &str, now: Instant) -> Vec<Action> {
    press(core, "pick", &[uuid_for(name).as_str()], now)
}

fn no_answer(name: &str) -> Event {
    fetched_with_limit(player(name), 500, "", None)
}

#[test]
fn only_a_pick_reads_a_profile_and_only_the_one_of_that_player() {
    let (mut core, now, opening) = opened(&each_source());
    assert_eq!(reads(&opening), NOBODY);
    let mut stepped = press(&mut core, "review", &[], now);
    stepped.extend(press(&mut core, "skip", &[], now));
    stepped.extend(press(&mut core, "list", &[], now));
    assert_eq!(reads(&stepped), NOBODY);

    let picked = pick(&mut core, "Lanternmoth", now);
    assert_eq!(reads(&picked), [&player("Lanternmoth")]);
    let profile = named(Some("lantern.moth"));
    let read = core.handle(fetched(player("Lanternmoth"), &profile), now);
    assert_eq!(reads(&read), NOBODY);
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(
        list.contains("Lanternmoth → <@101> · Hypixel profile"),
        "{list}"
    );
}

#[test]
fn new_members_in_the_list_cause_no_read_while_the_page_is_open() {
    let guild = Guild {
        players: &["Mossy", "Quill"],
        ..each_source()
    };
    let (mut core, now) = unlisted_core(&guild, &["Lanternmoth", "Quill", "OldFern"]);
    let mut actions = open_page(&mut core, &guild, now);
    actions.extend(feed(&mut core, guild_list(guild.players), now));
    actions.extend(core.handle(mojang("Mossy"), now));
    actions.extend(core.handle(line("[VIP] Lanternmoth joined the guild!"), now));
    let list = text(&shown(&mut core, "list", &[], now));
    assert!(list.contains("**3 members aren't linked**"), "{list}");
    assert_eq!(reads(&actions), NOBODY);
}

#[test]
fn a_pick_from_an_old_menu_reads_nobody_and_shows_the_list() {
    let (mut core, now, _) = opened(&each_source());
    core.handle(line("[VIP] Mossy left the guild!"), now);
    pick(&mut core, "Pebble_Miner", now);
    press(&mut core, "member", &["103"], now);
    for (name, why) in [
        ("Mossy", "left"),
        ("Pebble_Miner", "linked"),
        ("Stranger", "never in the guild"),
    ] {
        press(&mut core, "review", &[], now);
        let picked = pick(&mut core, name, now);
        assert_eq!(reads(&picked), NOBODY, "{why}");
        let list = text(panel_of(&picked));
        assert!(
            list.contains("**3 members aren't linked**"),
            "{why}: {list}"
        );
    }
}

#[test]
fn the_card_says_that_the_read_runs_and_that_it_failed() {
    let (mut core, now, _) = opened(&each_source());
    let reading = text(panel_of(&pick(&mut core, "Quill", now)));
    assert_eq!(
        reading,
        format!(
            "## Link members · 5 of 5\n### Quill\nRank **Member**\n{READING}\n\
             -# 0 linked · 0 skipped"
        )
    );
    core.handle(no_answer("Quill"), now);
    // A pick without a member changes nothing and draws the card again.
    let failed = text(&shown(&mut core, "member", &[], now));
    assert_eq!(
        failed,
        format!(
            "## Link members · 5 of 5\n### Quill\nRank **Member**\n\
             No suggestion. Pick their Discord member, or skip.\n{NO_ANSWER}\n\
             -# 0 linked · 0 skipped"
        )
    );

    let again = pick(&mut core, "Quill", now);
    assert_eq!(reads(&again), [&player("Quill")]);
    let again = text(panel_of(&again));
    assert!(again.contains(READING), "{again}");
    assert!(!again.contains(NO_ANSWER), "{again}");
    core.handle(fetched(player("Quill"), &named(None)), now);
    let read = text(&shown(&mut core, "member", &[], now));
    assert!(read.contains("No suggestion."), "{read}");
    assert!(!read.contains(READING), "{read}");
    assert!(!read.contains(NO_ANSWER), "{read}");
}

#[test]
fn a_card_with_a_name_match_says_too_that_the_read_runs_and_that_it_failed() {
    let (mut core, now, _) = opened(&each_source());
    let match_line = "-# Same name as their Minecraft name. Check that it's them.";
    let reading = text(panel_of(&pick(&mut core, "Mossy", now)));
    assert!(
        reading.contains(&format!("{match_line}\n{READING}")),
        "{reading}"
    );
    core.handle(no_answer("Mossy"), now);
    let failed = text(&shown(&mut core, "member", &[], now));
    assert!(
        failed.contains(&format!("{match_line}\n{NO_ANSWER}")),
        "{failed}"
    );
    let next = text(&shown(&mut core, "skip", &[], now));
    assert!(!next.contains(NO_ANSWER), "{next}");
}

// Staff only stepped to the player, so no read of the page failed.
#[test]
fn a_failed_read_of_a_link_command_does_not_show_on_the_card() {
    let (mut core, now, _) = opened(&Guild {
        players: &["PolarBlunk"],
        profiles: &[],
        server: vec![server_member(101, "lantern.moth", None, None)],
        roles: vec![],
    });
    press(&mut core, "review", &[], now);
    assert_eq!(reads(&link_asks(&mut core, now)), [&player("PolarBlunk")]);
    core.handle(no_answer("PolarBlunk"), now);
    let card = text(&shown(&mut core, "member", &[], now));
    assert!(card.contains("No suggestion."), "{card}");
    assert!(!card.contains(NO_ANSWER), "{card}");
}

// The player can have another Discord account by now, and Link suggested trusts the profile.
#[test]
fn the_page_opens_without_the_profile_names_that_are_three_hours_old() {
    let guild = each_source();
    let (mut core, now, _) = opened(&guild);
    pick(&mut core, "Lanternmoth", now);
    let profile = named(Some("lantern.moth"));
    core.handle(fetched(player("Lanternmoth"), &profile), now);
    for (seconds, suggested) in [(10_799, true), (10_800, false)] {
        let later = now + Duration::from_secs(seconds);
        open_page(&mut core, &guild, later);
        let list = text(&shown(&mut core, "list", &[], later));
        assert_eq!(
            list.contains("Lanternmoth → <@101> · Hypixel profile"),
            suggested,
            "{seconds}: {list}"
        );
    }
}

#[test]
fn the_page_promises_a_read_only_with_an_api_key() {
    for lookups in [true, false] {
        let (mut core, now) =
            connected_core_with((settings().with_lookups(lookups), Kept::default()));
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        feed(&mut core, guild_list(&["Quill"]), now);
        core.handle(mojang("Quill"), now);
        admin_opens(&mut core, now);
        let page = text(&shown(&mut core, "list", &[], now));
        assert_eq!(
            page.contains("Picking a player reads their Hypixel profile."),
            lookups,
            "{page}"
        );
        let picked = pick(&mut core, "Quill", now);
        assert_eq!(reads(&picked).len(), usize::from(lookups), "{picked:?}");
        let card = text(panel_of(&picked));
        assert_eq!(card.contains(READING), lookups, "{card}");
    }
}
