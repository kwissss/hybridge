use super::competition_world::{World, november, refusal};
use super::panel::{labels, panel_of, rows, text};
use super::setting_entries::audits;
use super::*;

const PAGE: &str = "competitions";
const HEAD: &str = "## Competitions\nMembers compete for the most coleweight.";
const RED: u32 = 0xED4245;

// Winter Rush from the 16th to the 18th, and Spring Dig from the 20th to the 21st.
fn two_planned(name: &str) -> World {
    let mut world = World::new(name);
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world.wait(5);
    assert_eq!(world.plan("Spring Dig", "2023-11-20", "2023-11-21"), None);
    world.wait(5);
    world.forget();
    world
}

fn id_of(world: &World, name: &str) -> u64 {
    let stored = world.stored();
    let competition = stored.iter().find(|stored| stored.name == name);
    competition.expect("a competition").id
}

// The name and the days of each competition.
fn stored(world: &World) -> Vec<(String, SystemTime, SystemTime)> {
    let stored = world.stored().into_iter();
    stored
        .map(|stored| (stored.name, stored.first, stored.last))
        .collect()
}

fn form(actions: &[Action]) -> (&str, Vec<(&str, &str)>) {
    let Some(Action::PanelRespond {
        response: PanelResponse::Form { title, fields, .. },
        ..
    }) = actions.first()
    else {
        panic!("no form: {actions:?}");
    };
    let fields = (fields.iter()).map(|field| (field.label.as_str(), field.value.as_str()));
    (title, fields.collect())
}

fn change(world: &mut World, name: &str, values: &[&str]) -> Vec<Action> {
    let control = format!("{PAGE}:changed:{}", id_of(world, name));
    world.on_page(PAGE, &control, values)
}

#[test]
fn the_page_lists_the_competitions_and_plans_a_new_one() {
    let mut world = World::new("page-list");
    let plan = "**Plan a competition**\nAsks for the name and the days.";
    let opened = world.open(PAGE);
    assert_eq!(
        text(panel_of(&opened)),
        format!("{HEAD}\nNo competition is planned.\n{plan}")
    );
    let asked = world.on_page(PAGE, "competitions:plan", &[]);
    assert_eq!(
        form(&asked),
        (
            "Plan a competition",
            vec![
                ("Name", ""),
                ("First day in UTC, such as 2023-11-14", ""),
                ("Last day, which counts in full", ""),
                ("Last day to sign up (optional)", "")
            ]
        )
    );
    let control = "competitions:save";
    let planned = world.on_page(
        PAGE,
        control,
        &[" *Winter* Rush ", "2023-11-16", "2023-11-18", ""],
    );
    let shown = panel_of(&planned);
    assert_eq!(
        text(shown),
        format!(
            "{HEAD}\n**\\*Winter\\* Rush** starts <t:1700092800:R>\n-# 2023-11-16 to 2023-11-18 UTC · \
             nobody signed up yet\n{plan}"
        )
    );
    assert_eq!(rows(shown)[0], ["Change", "Players", "Cancel"]);
    assert_eq!(
        audits(&planned),
        [
            "Competition \\*Winter\\* Rush · Members › Competitions\n**Before:** none\n**After:** \
             2023-11-16 to 2023-11-18 UTC"
        ]
    );
    world.in_game("Bob", "!comp join");
    world.go_to(november(16, 1, 0));
    let running = world.open(PAGE);
    let row = "**\\*Winter\\* Rush** ends <t:1700352000:R>\n-# 2023-11-16 to 2023-11-18 UTC · 1 signed up";
    assert_eq!(text(panel_of(&running)), format!("{HEAD}\n{row}\n{plan}"));
    // The section on the page above.
    let topic = world.open("members_topic");
    let topic = text(panel_of(&topic));
    assert!(
        topic.contains("Competitions\n-# \\*Winter\\* Rush is running"),
        "{topic}"
    );
}

#[test]
fn a_competition_needs_a_name_and_days_that_come() {
    let mut world = World::new("page-refusals");
    let day = "Write each day like 2023-11-14.";
    for (values, answer) in [
        (
            ["  ", "2023-11-16", "2023-11-18"],
            "Give the competition a name.",
        ),
        (["Rush", "16.11.2023", "2023-11-18"], day),
        (["Rush", "2023-11-16", "2023-11-31"], day),
        (
            ["Rush", "2023-11-13", "2023-11-18"],
            "The first day has to be today or later. Today is 2023-11-14 in UTC.",
        ),
        (
            ["Rush", "2023-11-16", "2023-11-15"],
            "The last day can't be before the first day.",
        ),
        (
            ["Rush", "2023-11-16", "2024-11-15"],
            "A competition can take at most 365 days.",
        ),
    ] {
        let [name, first, last] = values;
        let refused = world.plan(name, first, last);
        assert_eq!(
            refused,
            Some(format!("**Settings**\n{answer}")),
            "{values:?}"
        );
    }
    assert_eq!(stored(&world), []);
    assert_eq!(world.plan("A year", "2023-11-16", "2024-11-14"), None);
    // One day is enough.
    assert_eq!(world.plan("A day", "2023-11-15", "2023-11-15"), None);
}

#[test]
fn competitions_never_overlap() {
    let mut world = two_planned("page-overlap");
    let overlap = |name: &str, days: &str| {
        Some(format!(
            "**Settings**\nThese days overlap with {name}, which takes {days}."
        ))
    };
    let winter = overlap("Winter Rush", "2023-11-16 to 2023-11-18 UTC");
    let spring = overlap("Spring Dig", "2023-11-20 to 2023-11-21 UTC");
    assert_eq!(world.plan("Rush", "2023-11-18", "2023-11-19"), winter);
    assert_eq!(world.plan("Rush", "2023-11-14", "2023-11-16"), winter);
    assert_eq!(world.plan("Rush", "2023-11-17", "2023-11-17"), winter);
    assert_eq!(world.plan("Rush", "2023-11-19", "2023-11-30"), spring);
    let moved = change(
        &mut world,
        "Winter Rush",
        &["Rush", "2023-11-17", "2023-11-20", ""],
    );
    assert_eq!(refusal(&moved), spring);
    world.go_to(november(16, 12, 0));
    let moved = change(&mut world, "Winter Rush", &["2023-11-20", ""]);
    assert_eq!(refusal(&moved), spring);
    assert_eq!(world.stored().len(), 2);
    // The day between them is free.
    assert_eq!(world.plan("Rush", "2023-11-19", "2023-11-19"), None);
}

#[test]
fn the_name_and_the_days_change_until_the_start() {
    let mut world = World::new("page-change");
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.wait(5);
    world.forget();
    let id = id_of(&world, "Winter Rush");
    let asked = world.on_page(PAGE, &format!("{PAGE}:change:{id}"), &[]);
    assert_eq!(
        form(&asked),
        (
            "Change the competition",
            vec![
                ("Name", "Winter Rush"),
                ("First day in UTC, such as 2023-11-14", "2023-11-16"),
                ("Last day, which counts in full", "2023-11-18"),
                ("Last day to sign up (optional)", "")
            ]
        )
    );
    // The days may overlap with its own old ones.
    let changed = change(
        &mut world,
        "Winter Rush",
        &["Ice Rush", "2023-11-17", "2023-11-19", ""],
    );
    let (first, last) = (november(17, 0, 0), november(19, 0, 0));
    assert_eq!(stored(&world), [("Ice Rush".into(), first, last)]);
    assert_eq!(
        audits(&changed),
        [
            "Competition Winter Rush · Members › Competitions\n**Before:** Winter Rush, \
             2023-11-16 to 2023-11-18 UTC\n**After:** Ice Rush, 2023-11-17 to 2023-11-19 UTC"
        ]
    );
    world.wait(5);
    let [(101, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert!(card.sections[0].starts_with("## 🏆 Ice Rush\n"));
    assert_eq!(world.lines, Vec::<String>::new());
    // The same values change nothing.
    let same = change(
        &mut world,
        "Ice Rush",
        &["Ice Rush", "2023-11-17", "2023-11-19", ""],
    );
    assert_eq!(audits(&same), Vec::<String>::new());
}

#[test]
fn after_the_start_only_the_last_day_moves_and_only_to_a_later_one() {
    let mut world = two_planned("page-extend");
    world.in_game("Alex", "!comp join");
    let id = id_of(&world, "Winter Rush");
    world.go_to(november(16, 12, 0));
    world.forget();
    let asked = world.on_page(PAGE, &format!("{PAGE}:change:{id}"), &[]);
    assert_eq!(
        form(&asked),
        (
            "Change the competition",
            vec![
                ("Last day in UTC, which counts in full", "2023-11-18"),
                ("Last day to sign up (optional)", "")
            ]
        )
    );
    // A form from before the start.
    let old = change(
        &mut world,
        "Winter Rush",
        &["Rush", "2023-11-17", "2023-11-19", ""],
    );
    let started =
        "**Settings**\nWinter Rush has started since you opened this form. Open it again.";
    assert_eq!(refusal(&old).unwrap(), started);
    let later =
        "**Settings**\nWinter Rush has started, so its last day can only move to a later one.";
    let earlier = change(&mut world, "Winter Rush", &["2023-11-17", ""]);
    assert_eq!(refusal(&earlier).unwrap(), later);
    change(&mut world, "Winter Rush", &["2023-11-19", ""]);
    world.wait(5);
    let [(_, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert!(card.sections[0].ends_with("**Ends** <t:1700438400:F>, <t:1700438400:R>"));
    world.weigh(&[(ALEX, 105.0)]);
    world.go_to(november(19, 12, 0));
    let line = world.in_game("Alex", "!comp");
    assert_eq!(
        line,
        "The first in Winter Rush is Alex with 5. It ends in 11h 59m."
    );
    world.go_to(november(20, 0, 10));
    let result = "Winter Rush is over. The winner is Alex with 5.";
    // Spring Dig starts at the same midnight.
    assert_eq!(world.lines.len(), 2);
    assert!(world.lines.iter().any(|i| i == result), "{:?}", world.lines);
}

#[test]
fn a_competition_whose_last_reads_come_no_longer_moves() {
    let mut world = World::new("page-ending");
    world.plan("Winter Rush", "2023-11-14", "2023-11-14");
    world.in_game("Alex", "!comp join");
    world.shows.remove(&ALEX);
    world.go_to(november(15, 0, 5));
    let moved = change(&mut world, "Winter Rush", &["2023-11-16", ""]);
    let over = "**Settings**\nWinter Rush is over. Its result comes within an hour.";
    assert_eq!(refusal(&moved).unwrap(), over);
}

#[test]
fn an_admin_cancels_a_competition_after_a_question() {
    let mut world = two_planned("page-cancel");
    let (winter, spring) = (id_of(&world, "Winter Rush"), id_of(&world, "Spring Dig"));
    world.go_to(november(16, 1, 0));
    world.forget();
    let asked = world.on_page(PAGE, &format!("{PAGE}:cancel:{winter}"), &[]);
    let shown = panel_of(&asked);
    assert!(text(shown).contains("Cancel **Winter Rush**? Its sign-ups and gains go."));
    assert_eq!(rows(shown)[0], ["Yes, cancel it", "Keep it"]);
    let kept = world.handle(super::panel::panel_press("competitions:keep", &[], "b1"));
    assert_eq!(rows(panel_of(&kept))[0], ["Change", "Players", "Cancel"]);
    assert_eq!(world.stored().len(), 2);
    let cancelled = world.on_page(PAGE, &format!("{PAGE}:cancelled:{winter}"), &[]);
    assert_eq!(
        audits(&cancelled),
        [
            "Competition Winter Rush · Members › Competitions\n**Before:** 2023-11-16 to \
             2023-11-18 UTC\n**After:** cancelled"
        ]
    );
    world.on_page(PAGE, &format!("{PAGE}:cancelled:{spring}"), &[]);
    assert_eq!(world.stored(), []);
    // The card of the start, and the one of Spring Dig.
    let shown: Vec<_> = (world.edits.iter())
        .map(|(message, card, enabled)| (*message, card.color, card.sections.concat(), *enabled))
        .collect();
    let text = |name: &str| format!("## 🏆 {name}\nThis competition was cancelled.");
    assert_eq!(
        shown,
        [
            (103, Some(RED), text("Winter Rush"), false),
            (102, Some(RED), text("Spring Dig"), false)
        ]
    );
    world.go_to(november(22, 0, 0));
    assert_eq!(world.lines, Vec::<String>::new());
    assert_eq!(world.posts, []);
    // A second press finds nothing to cancel.
    let again = world.on_page(PAGE, &format!("{PAGE}:cancelled:{spring}"), &[]);
    assert_eq!(audits(&again), Vec::<String>::new());
}

#[test]
fn a_card_that_discord_posts_after_the_cancel_says_so() {
    let (mut core, now) = settled_core_with(super::coleweight_rounds::leaderboards_on());
    let open = super::panel::member_press("open:competitions", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let values = ["Winter Rush", "2023-11-16", "2023-11-18", ""];
    let save = super::panel::panel_press("competitions:save", &values, "b1");
    let mut planned = core.handle(save, now);
    planned.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let id = planned.iter().find_map(|action| match action {
        Action::Save(Part::Competitions(CompetitionChange::Written(planned))) => Some(planned.id),
        _ => None,
    });
    let tag = planned.iter().find_map(|action| match action {
        Action::Post { tag, .. } => Some(*tag),
        _ => None,
    });
    let cancel = format!("competitions:cancelled:{}", id.expect("a competition"));
    core.handle(super::panel::panel_press(&cancel, &[], "b1"), now);
    let message = Some(MessageRef {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(5).unwrap(),
    });
    let tag = tag.expect("a post");
    let edits = core.handle(Event::Posted { tag, message }, now);
    let [Action::EditMessage { card, enabled, .. }] = &edits[..] else {
        panic!("{edits:?}");
    };
    assert!(!enabled);
    assert!(card.sections[0].ends_with("This competition was cancelled."));
}

#[test]
fn turning_off_coleweight_or_the_leaderboards_asks_and_cancels_all() {
    for (name, control, confirm, question) in [
        (
            "page-off-coleweight",
            "toggle:coleweight.enabled",
            "confirm_off:coleweight.enabled",
            "Turn off coleweight? This cancels Winter Rush and Spring Dig.",
        ),
        (
            "page-off-leaderboards",
            "toggle:coleweight.leaderboards",
            "confirm_off:coleweight.leaderboards",
            "Turn off coleweight leaderboards? This cancels Winter Rush and Spring Dig.",
        ),
        (
            "page-off-reset",
            "reset:commands",
            "confirm_reset:commands",
            "Reset all settings on this page? This cancels Winter Rush and Spring Dig.",
        ),
    ] {
        let mut world = two_planned(name);
        let asked = world.on_page("commands", control, &[]);
        assert!(text(panel_of(&asked)).ends_with(question), "{asked:?}");
        assert!(labels(panel_of(&asked)).ends_with(&[
            if control.starts_with("reset") {
                "Reset"
            } else {
                "Turn off"
            },
            "Cancel"
        ]));
        world.wait(5);
        assert_eq!(world.stored().len(), 2);
        // Without a yes, nothing changes.
        let kept = world.handle(super::panel::panel_press(
            "cancel_question:commands",
            &[],
            "b1",
        ));
        assert!(!text(panel_of(&kept)).contains("Winter Rush"));
        world.on_page("commands", confirm, &[]);
        world.wait(5);
        assert_eq!(world.stored(), []);
        let closed: Vec<(u64, bool)> = (world.edits.iter())
            .map(|(message, _, enabled)| (*message, *enabled))
            .collect();
        assert_eq!(closed, [(101, false), (102, false)]);
        let opened = world.open(PAGE);
        assert_eq!(
            text(panel_of(&opened)),
            format!(
                "{HEAD}\n> ⚠️ **Competitions are off** until the coleweight leaderboards are on. Turn \
                 them on under Chat › Commands."
            )
        );
        assert_eq!(panel_of(&opened).color, YELLOW);
        let off = "**Settings**\nTurn on the coleweight leaderboards under Chat › Commands first.";
        let refused = world.plan("Rush", "2023-11-16", "2023-11-18");
        assert_eq!(refused.unwrap(), off);
    }
}

#[test]
fn without_a_competition_the_leaderboards_turn_off_at_once() {
    let mut world = World::new("page-off-at-once");
    world.plan("Winter Rush", "2023-11-14", "2023-11-14");
    world.go_to(november(15, 0, 5));
    // The result stays.
    let toggle = "toggle:coleweight.leaderboards";
    let turned = world.on_page("commands", toggle, &[]);
    assert_eq!(audits(&turned).len(), 1);
    world.wait(5);
    assert_eq!(world.stored().len(), 1);
}

#[test]
fn at_most_five_competitions_wait_at_once() {
    let mut world = World::new("page-five");
    for day in 15..20 {
        let day = format!("2023-11-{day}");
        assert_eq!(world.plan(&format!("Rush {day}"), &day, &day), None);
    }
    let refused = world.plan("Rush", "2023-11-25", "2023-11-25");
    let full = "**Settings**\nThere are already 5 competitions. Cancel one first.";
    assert_eq!(refused.unwrap(), full);
    // Each has an ID of its own, although all came in one second.
    let ids: std::collections::BTreeSet<u64> =
        world.stored().iter().map(|stored| stored.id).collect();
    assert_eq!(ids.len(), 5);
}
