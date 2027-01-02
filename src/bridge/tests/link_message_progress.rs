// Which answer Check my progress on the link message gives, by what the bridge knows about the
// guild and the player.
use super::account_leaves::LEFT;
use super::auto_rank_runs::logged_in_with;
use super::auto_ranks::{guild, profile, rule};
use super::members_page::fetches;
use super::name_changes::mojang_fails;
use super::next_rank_promotions::check;
use super::next_ranks::{member_start, start};
use super::other_guild::{World, moved};
use super::own_permissions::NO_PERMISSIONS;
use super::player_links::{link, press};
use super::roles::synced_settings;
use super::*;

const PROGRESS: &str = "link-message:rank";
const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";
const NEXT_RANK: &str = "nextrank";
const REQUIREMENTS: &str = "requirements";

// The guild asks for level 200, and Elite for 201. Member 7 is Alex, and member 8 is Bob.
pub(super) fn with_links(steve: &str) -> (Settings, Kept) {
    let (settings, kept) = start(vec![member_start(), rule("Elite", None, None, Some(201))]);
    let names = [
        (ALEX, "Alex", 1_699_000_000),
        (STEVE, steve, 1_699_000_000),
        (BOB, "Bob", 1_699_000_000),
    ];
    let kept = Kept {
        links: vec![link(7, "Alex"), link(8, "Bob")],
        player_names: seen_members(&names).player_names,
        ..kept
    };
    (settings.with_min_level(200), kept)
}

fn member_list() -> Vec<Event> {
    members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Elite --"),
        members_page::listed("[VIP] OldSteve ●  ", &[true]),
        line("                             -- Member --"),
        members_page::listed("[MVP+] Alex ●  ", &[true]),
    ])
}

// The list shows Alex and OldSteve, and Mojang gives this answer about a name that the bridge does
// not know.
pub(super) fn listed(
    (settings, kept): (Settings, Kept),
    unknown: fn(&str) -> Event,
) -> (Core, Instant) {
    let (mut core, now, mut actions) =
        logged_in_with((settings, kept), &GUILD_MASTER, member_list());
    actions.extend(core.handle(Event::Tick, now));
    for fetch in fetches(&actions) {
        if let Fetch::UuidOfName(name) = fetch {
            core.handle(unknown(name), now);
        }
    }
    (core, now)
}

fn unlisted((settings, kept): (Settings, Kept)) -> (Core, Instant) {
    connected_core_with((settings, kept))
}

// Everybody has level 200.
pub(super) fn level_200(fetch: &Fetch) -> Event {
    let body = match fetch {
        Fetch::Profiles(uuid) => profile(*uuid, 20_000),
        _ => guild(),
    };
    fetched(fetch.clone(), &body)
}

pub(super) fn last_card(actions: &[Action]) -> Card {
    let mut cards = actions.iter().filter_map(|action| match action {
        Action::EditResponse { card, .. }
        | Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        } => Some(card.clone()),
        _ => None,
    });
    cards.next_back().expect("an answer")
}

pub(super) fn typed(name: &str, member: u64, (mut core, now): (Core, Instant)) -> Card {
    last_card(&check(
        &mut core,
        slash(name, member, "t1"),
        &level_200,
        now,
    ))
}

// The press gives the answer that the command gives the member, and only the member sees it.
fn assert_runs(case: &str, member: u64, expected: &str, core: impl Fn() -> (Core, Instant)) {
    let (mut pressed, now) = core();
    let actions = check(&mut pressed, press(PROGRESS, member), &level_200, now);
    let Some(Action::Respond { response, .. }) = actions.first() else {
        panic!("{case}: {actions:?}");
    };
    let private = matches!(
        response,
        Response::Deferred { ephemeral: true } | Response::PrivateCard(_)
    );
    assert!(private, "{case}: {response:?}");
    let shown = last_card(&actions);
    let lines = sends_over_time(&mut pressed, actions, now);
    let chat = |action: &&Action| matches!(action, Action::SendInGame(text) if text.starts_with("gc ") || text.starts_with("oc "));
    assert_eq!(lines.iter().find(chat), None, "{case}");
    assert_eq!(shown, typed(expected, member, core()), "{case}");
    let other = [NEXT_RANK, REQUIREMENTS]
        .into_iter()
        .find(|name| *name != expected);
    assert_ne!(
        shown,
        typed(other.unwrap(), member, core()),
        "{case}: control"
    );
}

#[test]
fn the_press_runs_the_command_that_helps_the_player() {
    type State = fn((Settings, Kept)) -> (Core, Instant);
    // The name that the bridge has of Steve decides whether it knows the OldSteve of the list. The
    // text is the one of /nextrank, which shows what the bridge knows about the player.
    let cases: [(&str, u64, &str, State, &str, &str); 5] = [
        (
            "in the guild",
            7,
            "OldSteve",
            |start| listed(start, no_player),
            "Elite",
            NEXT_RANK,
        ),
        (
            "outside the guild",
            8,
            "OldSteve",
            |start| listed(start, no_player),
            "Bob isn't in the guild.",
            REQUIREMENTS,
        ),
        (
            "before the first member list",
            8,
            "OldSteve",
            unlisted,
            "Try again in a minute.",
            NEXT_RANK,
        ),
        (
            "the lookup of a listed name failed",
            8,
            "NewSteve",
            |start| listed(start, mojang_fails),
            "Try again in a minute.",
            REQUIREMENTS,
        ),
        (
            "the list has an old name",
            8,
            "NewSteve",
            |start| listed(start, no_player),
            "Hybridge can't tell yet whether Bob is in the guild.",
            REQUIREMENTS,
        ),
    ];
    for (case, member, steve, state, known, runs) in cases {
        let on = || state(with_links(steve));
        let shows = typed(NEXT_RANK, member, on()).sections.join("\n");
        assert!(shows.contains(known), "{case}: {shows}");
        assert_runs(case, member, runs, on);
        let off = || {
            let (settings, kept) = with_links(steve);
            state((settings.with_auto_ranks(false), kept))
        };
        assert_runs(&format!("{case}, ranks off"), member, REQUIREMENTS, off);
    }
}

#[test]
fn a_member_gets_the_requirements_while_the_bridge_can_give_no_ranks() {
    let without_key = || {
        let (settings, kept) = with_links("OldSteve");
        listed((settings.with_lookups(false), kept), no_player)
    };
    assert_runs("no key", 7, REQUIREMENTS, without_key);
    let without_permission = || {
        let (core, now, _) = logged_in_with(with_links("OldSteve"), &NO_PERMISSIONS, member_list());
        (core, now)
    };
    assert_runs("no permission", 7, REQUIREMENTS, without_permission);
}

#[test]
fn a_member_gets_the_requirements_while_no_admin_confirmed_the_guild() {
    let settings = (synced_settings().0)
        .with_auto_ranks(true)
        .with_min_level(200);
    let mut world = World::with(settings, "link-message-other-guild");
    let pressed = world.handle(press(PROGRESS, 8));
    assert!(fetches(&pressed).is_empty(), "/nextrank without a rule");
    moved(&mut world);
    world.now += Duration::from_secs(60);
    let pressed = world.handle(press(PROGRESS, 8));
    assert_eq!(fetches(&pressed), [&Fetch::Profiles(ALEX)]);
    let answered = world.handle(level_200(&Fetch::Profiles(ALEX)));
    let shown = last_card(&answered).sections.join("\n");
    assert!(
        shown.contains("SkyBlock level 200 (has **200**)"),
        "{shown}"
    );
}

#[test]
fn a_press_while_the_bridge_account_is_outside_a_guild_shows_the_requirements() {
    let after_a_restart = || {
        let (mut core, now) = connected_core_with(with_links("OldSteve"));
        core.handle(account_login("TIDEWATERRRRRRRR"), now);
        core.handle(line(OUTSIDE_GUILD), now);
        (core, now)
    };
    let after_it_left = || {
        let (mut core, now) = listed(with_links("OldSteve"), no_player);
        core.handle(line(LEFT), now);
        (core, now)
    };
    for member in [7, 8] {
        assert_runs("after a restart", member, REQUIREMENTS, after_a_restart);
        assert_runs("after it left", member, REQUIREMENTS, after_it_left);
    }
}

#[test]
fn a_guild_without_requirements_says_so_to_a_player_outside_it() {
    let (settings, kept) = with_links("OldSteve");
    let (mut core, now) = listed((settings.with_min_level(0), kept), no_player);
    let none = answer("Requirements", "This guild has no minimums.", GREEN);
    assert_eq!(
        core.handle(press(PROGRESS, 8), now),
        [Action::Respond {
            interaction: interaction("b1"),
            response: Response::PrivateCard(none),
        }]
    );
}

#[test]
fn two_presses_at_once_read_the_profile_once() {
    for (member, player) in [(7, ALEX), (8, BOB)] {
        let (mut core, now) = listed(with_links("OldSteve"), no_player);
        let first = core.handle(press(PROGRESS, member), now);
        let second = core.handle(press(PROGRESS, member), now);
        assert_eq!(fetches(&first), [&Fetch::Profiles(player)]);
        assert_eq!(fetches(&second), Vec::<&Fetch>::new());
    }
}

fn press_without_a_link(settings: Settings) -> Vec<Action> {
    let (mut core, now) = ready_core_with((settings, Kept::default()));
    let first = core.handle(press(PROGRESS, 9), now);
    // No cooldown starts.
    assert_eq!(core.handle(press(PROGRESS, 9), now), first);
    first
}

#[test]
fn a_press_without_a_link_shows_what_the_guild_asks_for() {
    let level = settings().with_min_level(300).with_coleweight(true);
    let both = level.clone().with_max_coleweight_place(Some(5_000));
    let compare = "Link your Minecraft account to see how you compare.";
    let asks_both = format!(
        "The guild asks for SkyBlock level 300 and a place in the top 5,000 in Coleweight. {compare}"
    );
    for (case, settings, text) in [
        ("both", both.clone(), asks_both.clone()),
        (
            "checks that can't run",
            both.clone().with_lookups(false).with_coleweight(false),
            asks_both,
        ),
        (
            "only the level",
            level,
            format!("The guild asks for SkyBlock level 300. {compare}"),
        ),
        (
            "only the place",
            both.with_min_level(0),
            format!("The guild asks for a place in the top 5,000 in Coleweight. {compare}"),
        ),
        (
            "nothing",
            settings(),
            "Link your Minecraft account first.".into(),
        ),
    ] {
        let card = Card {
            color: Some(YELLOW),
            head: None,
            waits: None,
            sections: vec![text],
            buttons: vec![link_message::link_button()],
            footnote: None,
            spaced: false,
            undivided_buttons: true,
        };
        assert_eq!(
            press_without_a_link(settings),
            [Action::Respond {
                interaction: interaction("b1"),
                response: Response::PrivateCard(card),
            }],
            "{case}"
        );
    }
}
