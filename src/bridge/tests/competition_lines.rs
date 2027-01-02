use super::competition_world::{World, november};
use super::game_lines::REPEAT;
use super::*;

const PLANNED_LINE: &str = "Winter Rush starts on 2023-11-16. Whoever gains the most Coleweight by the end of 2023-11-18 UTC wins. Sign up with !comp join.";

fn planned_lines(world: &World) -> usize {
    let lines = world.lines.iter();
    lines.filter(|line| line.starts_with("Winter Rush")).count()
}

// The game answers nothing, so each message holds the queue for 4 seconds.
fn behind_messages(name: &str, count: u64) -> World {
    let mut world = World::new(name);
    world.chat_works = false;
    for id in 1..=count {
        world.handle(discord_with_id(id, &format!("hello {id}")));
    }
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world
}

#[test]
fn a_line_that_waited_too_long_in_the_queue_goes_out_once_the_queue_is_free() {
    let mut world = behind_messages("lines-late", 6);
    world.wait(14);
    assert_eq!(planned_lines(&world), 0);
    world.chat_works = true;
    world.wait(60);
    assert_eq!(world.lines.last().unwrap(), PLANNED_LINE);
    world.start_again();
    world.go_to(november(15, 12, 0));
    assert_eq!(planned_lines(&world), 1);
}

#[test]
fn a_line_that_a_disconnect_held_back_goes_out_within_an_hour_or_not_at_all() {
    for (name, minutes, expected) in [("lines-hour", 58, 1), ("lines-too-late", 62, 0)] {
        for restarts in [false, true] {
            let mut world = behind_messages(name, 1);
            world.wait(1);
            world.handle(Event::Disconnected(Side::Minecraft));
            world.chat_works = true;
            world.wait(minutes * 60);
            assert_eq!(planned_lines(&world), 0);
            if restarts {
                world.start_again();
            } else {
                world.handle(Event::Connected(Side::Minecraft));
                world.handle(english_header());
            }
            world.go_to(november(15, 12, 0));
            assert_eq!(planned_lines(&world), expected, "{minutes} {restarts}");
        }
    }
}

// It may have arrived.
#[test]
fn a_line_without_an_answer_and_a_refused_line_do_not_go_again() {
    let mut world = behind_messages("lines-unanswered", 0);
    world.go_to(november(14, 23, 0));
    assert_eq!(planned_lines(&world), 1);

    let mut world = behind_messages("lines-refused", 0);
    world.wait(1);
    // A repeated line goes once more with an ending.
    world.handle(line(REPEAT));
    world.wait(1);
    assert_eq!(planned_lines(&world), 2);
    world.handle(line(REPEAT));
    world.go_to(november(14, 23, 0));
    assert_eq!(planned_lines(&world), 2);
}

// The second try waits in the queue again, and Hypixel answered the first one.
#[test]
fn a_refused_line_whose_second_try_gets_too_old_does_not_go_again() {
    let mut world = behind_messages("lines-refused-late", 0);
    world.wait(0);
    world.handle(line(REPEAT));
    assert_eq!(planned_lines(&world), 1);
    world.handle(Event::Disconnected(Side::Minecraft));
    world.go_to(november(14, 22, 40));
    world.chat_works = true;
    world.handle(Event::Connected(Side::Minecraft));
    world.handle(english_header());
    world.go_to(november(14, 23, 0));
    assert_eq!(planned_lines(&world), 1);
}

// A Pridge client takes a line with ": " for a Discord message.
#[test]
fn no_line_holds_the_colon_of_a_name_before_a_space() {
    for (index, (name, shown)) in [
        ("Winter Rush:", "Winter Rush"),
        ("Winter Rush::", "Winter Rush"),
        ("Winter: Rush", "Winter - Rush"),
        ("Winter:: Rush", "Winter - Rush"),
        ("Rush 12:30", "Rush 12:30"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut world = World::new(&format!("lines-colon-{index}"));
        assert_eq!(world.plan(name, "2023-11-15", "2023-11-15"), None);
        world.wait(5);
        let mut lines = std::mem::take(&mut world.lines);
        lines.push(world.in_game("Bob", "!comp join"));
        lines.push(world.in_game("Bob", "!comp"));
        world.lines.clear();
        world.go_to(november(16, 0, 10));
        lines.append(&mut world.lines);
        lines.push(world.in_game("Bob", "!comp"));
        assert_eq!(lines.len(), 6, "{lines:?}");
        for line in lines {
            assert!(!line.contains(": ") && line.contains(shown), "{line}");
        }
    }
}

// The game shows a line of up to 252 bytes, and the second try has an ending of dots.
#[test]
fn the_line_of_a_long_name_keeps_the_way_to_sign_up_on_both_tries() {
    let planned = "starts on 2023-11-16";
    let started = "has started";
    let join = "Sign up with !comp join";
    let until = "Sign up with !comp join by the end of 2023-11-16 UTC";
    let (mut said, mut expected) = (vec![], vec![]);
    for (index, (first, sign_up_until, begins, sign_up, trees, dots)) in [
        ("2023-11-16", "", planned, join, 26, 27),
        ("2023-11-16", "2023-11-16", planned, until, 18, 31),
        ("2023-11-14", "", started, join, 28, 26),
        ("2023-11-14", "2023-11-16", started, until, 20, 30),
    ]
    .into_iter()
    .enumerate()
    {
        let mut world = World::new(&format!("lines-long-{index}"));
        world.chat_works = false;
        let name = "🎄".repeat(40);
        let plan = [name.as_str(), first, "2023-11-18", sign_up_until];
        let saved = world.on_page("competitions", "competitions:save", &plan);
        assert_eq!(super::competition_world::refusal(&saved), None);
        world.wait(1);
        world.handle(line(REPEAT));
        world.wait(1);
        let shown = format!(
            "{}… {begins}. Whoever gains the most Coleweight by the end of 2023-11-18 UTC wins. \
             {sign_up}.",
            "🎄".repeat(trees)
        );
        let again = format!("{shown} {}", ".".repeat(dots));
        expected.extend([shown, again]);
        said.append(&mut world.lines);
        // The card has room for the whole name.
        assert!(world.posts[0].sections[0].contains(&name));
    }
    assert_eq!(said, expected);
}
