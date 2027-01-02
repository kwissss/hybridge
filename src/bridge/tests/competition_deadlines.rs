use super::competition_world::{World, november, refusal};
use super::panel::{panel_of, text};
use super::setting_entries::audits;
use super::*;

const PAGE: &str = "competitions";
const WINTER: &str = "Winter Rush";
const CLOSED: &str = "Sign-ups for Winter Rush closed at the end of 2023-11-16 UTC.";

fn control(world: &World, action: &str) -> String {
    let stored = world.stored();
    let competition = stored.iter().find(|stored| stored.name == WINTER);
    format!("{PAGE}:{action}:{}", competition.unwrap().id)
}

fn submit(world: &mut World, action: &str, values: &[&str]) -> Vec<Action> {
    let control = control(world, action);
    world.on_page(PAGE, &control, values)
}

fn plan(world: &mut World, name: &str, days: [&str; 3]) -> Vec<Action> {
    let [first, last, until] = days;
    world.on_page(PAGE, "competitions:save", &[name, first, last, until])
}

// Winter Rush runs from the 16th to the 18th and takes sign-ups on its first day.
fn with_deadline(name: &str, players: &[&str]) -> World {
    let mut world = World::new(name);
    plan(
        &mut world,
        WINTER,
        ["2023-11-16", "2023-11-18", "2023-11-16"],
    );
    for player in players {
        world.in_game(player, "!comp join");
    }
    world.wait(5);
    world
}

fn signed_up(world: &World, name: &str) -> Vec<PlayerUuid> {
    let stored = world.stored();
    let competition = stored.iter().find(|stored| stored.name == name);
    competition.unwrap().sign_ups.iter().copied().collect()
}

#[test]
fn sign_ups_close_at_the_end_of_their_last_day() {
    let mut world = with_deadline("deadline-close", &["Alex"]);
    let planned = &world.posts[0];
    assert!(planned.sections[1].ends_with(
        "**Ends** · <t:1700352000:F>\n**Sign-ups close** · <t:1700179200:F>, <t:1700179200:R>"
    ));
    world.go_to(november(16, 0, 5));
    assert!(world.lines.iter().any(|line| line
        == "Winter Rush has started. Whoever gains the most Coleweight by the end of 2023-11-18 \
            UTC wins. Sign up with !comp join by the end of 2023-11-16 UTC."));
    world.go_to(november(16, 23, 50));
    let line = world.in_game("Bob", "!comp join");
    assert_eq!(line, "Bob signed up for Winter Rush. It ends in 2d.");
    world.go_to(november(16, 23, 59));
    world.forget();
    world.go_to(november(17, 0, 0));
    // The card in the guild channel says so at once. Leave stays.
    let [(_, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert!(card.sections[1].ends_with("\n**Sign-ups closed** · <t:1700179200:F>"));
    assert_eq!(
        card.sections.last().unwrap(),
        "**2** members have signed up."
    );
    let buttons: Vec<(&str, bool)> = (card.buttons.iter())
        .map(|button| (button.label, button.disabled))
        .collect();
    assert_eq!(buttons, [("Join", true), ("Leave", false)]);
    assert_eq!(world.in_game("Carl", "!comp join"), CLOSED);
    let join = format!("competition:{}:join", world.stored()[0].id);
    assert_eq!(
        world.presses(&join, 8),
        format!("**Competition**\n{CLOSED}")
    );
    assert_eq!(
        world.in_game("Bob", "!comp join"),
        "Bob is already signed up for Winter Rush."
    );
    assert_eq!(
        world.in_game("Bob", "!comp leave"),
        "Bob is no longer signed up for Winter Rush, and can't sign up again, because sign-ups are \
         closed."
    );
    assert_eq!(world.in_game("Bob", "!comp join"), CLOSED);
    // The gains count to the end as before, also after a restart.
    world.start_again();
    world.weigh(&[(ALEX, 105.0)]);
    world.go_to(november(18, 23, 59));
    assert_eq!(world.in_game("Carl", "!comp join"), CLOSED);
    world.go_to(november(19, 0, 5));
    assert_eq!(world.stored()[0].standings, [(ALEX, 5.0)]);
}

#[test]
fn sign_ups_can_close_before_the_start() {
    let mut world = World::new("deadline-early");
    plan(
        &mut world,
        WINTER,
        ["2023-11-16", "2023-11-18", "2023-11-14"],
    );
    world.go_to(november(15, 1, 0));
    let line = world.in_game("Bob", "!comp");
    assert_eq!(
        line,
        "Winter Rush starts in 22h 59m. Nobody has signed up yet. Sign-ups are closed."
    );
    world.forget();
    world.go_to(november(16, 0, 5));
    assert!(world.lines.iter().any(|line| line
        == "Winter Rush has started. Whoever gains the most Coleweight by the end of 2023-11-18 \
            UTC wins. Sign-ups are closed."));
}

#[test]
fn while_sign_ups_are_closed_a_command_reaches_the_next_competition() {
    let mut world = with_deadline("deadline-next", &["Alex"]);
    plan(&mut world, "Spring Dig", ["2023-11-20", "2023-11-21", ""]);
    world.go_to(november(17, 1, 0));
    let line = world.in_game("Bob", "!comp join");
    assert_eq!(line, "Bob signed up for Spring Dig. It starts in 2d 22h.");
    // Bob leaves the one with their sign-up.
    let line = world.in_game("Bob", "!comp leave");
    assert_eq!(line, "Bob is no longer signed up for Spring Dig.");
    world.in_game("Alex", "!comp join");
    assert_eq!(signed_up(&world, "Spring Dig"), [ALEX]);
    // Alex has both, and leaves the one that they can join again first.
    world.in_game("Alex", "!comp leave");
    assert_eq!(signed_up(&world, WINTER), [ALEX]);
    assert_eq!(signed_up(&world, "Spring Dig"), []);
    let line = world.in_game("Alex", "!comp leave");
    assert!(
        line.contains("Winter Rush, and can't sign up again"),
        "{line}"
    );
    let line = world.in_game("Carl", "!comp leave");
    assert_eq!(line, "Carl isn't signed up for Winter Rush.");
}

#[test]
fn the_page_takes_and_shows_the_last_day_to_sign_up() {
    let mut world = World::new("deadline-page");
    let refused = |world: &mut World, days, answer: &str| {
        let answer = format!("**Settings**\n{answer}");
        assert_eq!(refusal(&plan(world, WINTER, days)), Some(answer));
    };
    refused(
        &mut world,
        ["2023-11-16", "2023-11-18", "2023-11-19"],
        "The last day to sign up can't be after the last day.",
    );
    refused(
        &mut world,
        ["2023-11-16", "2023-11-18", "2023-11-13"],
        "The last day to sign up has to be today or later. Today is 2023-11-14 in UTC.",
    );
    refused(
        &mut world,
        ["2023-11-16", "2023-11-18", "tomorrow"],
        "Write each day like 2023-11-14.",
    );
    let planned = plan(
        &mut world,
        WINTER,
        ["2023-11-16", "2023-11-18", "2023-11-15"],
    );
    let days = "2023-11-16 to 2023-11-18 UTC, sign-ups until 2023-11-15";
    assert_eq!(
        audits(&planned),
        [format!(
            "Competition Winter Rush · Members › Competitions\n**Before** · none\n**After** · {days}"
        )]
    );
    assert!(text(panel_of(&planned)).contains(&format!("-# {days} · nobody signed up yet")));
    world.go_to(november(16, 1, 0));
    let form = submit(&mut world, "change", &[]);
    let Some(Action::PanelRespond {
        response: PanelResponse::Form { fields, .. },
        ..
    }) = form.first()
    else {
        panic!("no form: {form:?}");
    };
    let values: Vec<&str> = fields.iter().map(|field| field.value.as_str()).collect();
    assert_eq!(values, ["2023-11-18", "2023-11-15"]);
    // A day in the past stays while the last day moves.
    submit(&mut world, "changed", &["2023-11-19", "2023-11-15"]);
    let stored = &world.stored()[0];
    assert_eq!(stored.last, november(19, 0, 0));
    assert_eq!(stored.sign_up_until, Some(november(15, 0, 0)));
    assert_eq!(
        world.in_game("Bob", "!comp join"),
        "Sign-ups for Winter Rush closed at the end of 2023-11-15 UTC."
    );
    // Another day, or none, opens the sign-ups again.
    let opened = submit(&mut world, "changed", &["2023-11-19", ""]);
    assert_eq!(
        audits(&opened),
        [
            "Competition Winter Rush · Members › Competitions\n**Before** · 2023-11-16 to \
             2023-11-19 UTC, sign-ups until 2023-11-15\n**After** · 2023-11-16 to 2023-11-19 UTC"
        ]
    );
    world.wait(5);
    let (_, card, _) = world.edits.last().unwrap();
    assert!(!card.buttons[0].disabled);
    world.in_game("Bob", "!comp join");
    assert_eq!(signed_up(&world, WINTER), [BOB]);
}

// Only what was there before the removal comes back, so nobody gets in after the deadline.
#[test]
fn after_sign_ups_close_an_undone_removal_brings_back_only_an_old_sign_up() {
    let mut world = with_deadline("deadline-readmit", &["Alex"]);
    world.go_to(november(17, 1, 0));
    let mut audited = |player: &str| {
        submit(&mut world, "removed", &[player]);
        audits(&submit(&mut world, "readmitted", &[player])).remove(0)
    };
    let alex = audited("Alex");
    assert!(
        alex.ends_with("**Before** · Alex removed\n**After** · Alex signed up"),
        "{alex}"
    );
    let bob = audited("Bob");
    assert!(
        bob.ends_with("**Before** · Bob removed\n**After** · Bob not signed up"),
        "{bob}"
    );
    assert_eq!(signed_up(&world, WINTER), [ALEX]);
    assert_eq!(world.in_game("Bob", "!comp join"), CLOSED);
}
