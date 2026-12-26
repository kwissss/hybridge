use super::competition_world::{World, november};
use super::game_lines::REPEAT;
use super::*;

const PLANNED_LINE: &str = "Winter Rush starts on 2023-11-16. Whoever gains the most coleweight by the end of 2023-11-18 wins. Sign up with !comp join.";

fn planned_lines(world: &World) -> usize {
    let lines = world.lines.iter();
    lines.filter(|line| line.starts_with("Winter Rush")).count()
}

// The game answers nothing, so each message holds the queue for 3 seconds.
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
    world.go_to(november(14, 23, 0));
    assert_eq!(planned_lines(&world), 1);
}
