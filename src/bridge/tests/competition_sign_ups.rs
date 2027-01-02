use super::competition_world::{World, november};
use super::*;

const WINTER: &str = "Winter Rush";
const NO_COMPETITION: &str = "There is no competition to sign up for.";

// Winter Rush from the 16th to the 18th, and Spring Dig from the 20th to the 21st.
fn two_planned(name: &str) -> World {
    let mut world = World::new(name);
    // The next one is the one that starts first, not the one planned first.
    assert_eq!(world.plan("Spring Dig", "2023-11-20", "2023-11-21"), None);
    world.wait(5);
    assert_eq!(world.plan(WINTER, "2023-11-16", "2023-11-18"), None);
    world.wait(5);
    world.forget();
    world
}

fn button(world: &World, name: &str, action: &str) -> String {
    let stored = world.stored();
    let competition = stored.iter().find(|stored| stored.name == name).unwrap();
    format!("competition:{}:{action}", competition.id)
}

// The names of the competitions that the player signed up for.
fn signed_up(world: &World, uuid: PlayerUuid) -> Vec<String> {
    (world.stored().into_iter())
        .filter(|stored| stored.sign_ups.contains(&uuid))
        .map(|stored| stored.name)
        .collect()
}

#[test]
fn a_member_signs_up_and_off_in_the_game_without_a_link() {
    let mut world = World::new("sign-up-game");
    world.plan(WINTER, "2023-11-16", "2023-11-18");
    world.go_to(november(14, 23, 0));
    world.forget();
    let line = world.in_game("Bob", "!comp join");
    assert_eq!(line, "Bob signed up for Winter Rush. It starts in 1d.");
    assert_eq!(signed_up(&world, BOB), [WINTER]);
    let [(101, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert!(
        card.sections
            .contains(&"**1** member has signed up.".into())
    );
    world.forget();
    let again = world.in_game("Bob", "!comp join");
    assert_eq!(again, "Bob is already signed up for Winter Rush.");
    assert_eq!(world.edits, []);
    let off = world.in_game("Bob", "!comp leave");
    assert_eq!(off, "Bob is no longer signed up for Winter Rush.");
    assert_eq!(signed_up(&world, BOB), Vec::<String>::new());
    let again = world.in_game("Bob", "!competition leave");
    assert_eq!(again, "Bob isn't signed up for Winter Rush.");
}

#[test]
fn the_commands_and_the_buttons_on_discord_need_a_link_and_the_guild() {
    let mut world = two_planned("sign-up-discord");
    let join = button(&world, WINTER, "join");
    let title = |text: &str| format!("**Competition**\n{text}");
    let signed = "**Alex** signed up for **Winter Rush**. It starts <t:1700092800:R>.";
    // Member 7 is Alex.
    assert_eq!(world.on_discord("join"), signed);
    let leave = button(&world, WINTER, "leave");
    assert_eq!(
        world.presses(&leave, 7),
        "**Alex** is no longer signed up for **Winter Rush**."
    );
    assert_eq!(world.presses(&join, 7), signed);
    let no_link = title("You need a linked Minecraft account to sign up. Run /link first.");
    assert_eq!(world.presses(&join, 9), no_link);
    // Steve, who is member 8, leaves the guild.
    world.handle(line("[VIP] Steve left the guild!"));
    let outside = title("Only guild members can sign up.");
    assert_eq!(world.presses(&join, 8), outside);
    assert_eq!(signed_up(&world, STEVE), Vec::<String>::new());
    // After a start, the bridge first has to read the member list.
    world.members.clear();
    world.core = core_from((
        world.settings.clone(),
        Kept {
            links: vec![super::player_links::link(8, "Steve")],
            competitions: world.stored(),
            ..Kept::default()
        },
    ));
    let unknown = title("Hybridge doesn't know yet who is in the guild. Try again in a minute.");
    assert_eq!(world.presses(&join, 8), unknown);
}

#[test]
fn a_command_acts_on_the_running_competition_or_else_on_the_next_one() {
    let mut world = two_planned("sign-up-target");
    world.in_game("Bob", "!comp join");
    assert_eq!(signed_up(&world, BOB), [WINTER]);
    world.go_to(november(17, 12, 0));
    // Winter Rush runs.
    let line = world.in_game("Carl", "!comp join");
    assert_eq!(line, "Carl signed up for Winter Rush. It ends in 1d 11h.");
    world.go_to(november(19, 2, 0));
    // Its result is out, so Spring Dig is the next one.
    world.in_game("Carl", "!comp join");
    assert_eq!(signed_up(&world, CARL), ["Spring Dig", WINTER]);
    world.go_to(november(22, 2, 0));
    assert_eq!(world.in_game("Steve", "!comp join"), NO_COMPETITION);
    assert_eq!(world.in_game("Carl", "!comp leave"), NO_COMPETITION);
}

#[test]
fn a_button_acts_on_the_competition_of_its_card() {
    let mut world = two_planned("sign-up-button");
    let (winter, spring) = (
        button(&world, WINTER, "join"),
        button(&world, "Spring Dig", "join"),
    );
    world.go_to(november(16, 1, 0));
    // Winter Rush runs, and the card of Spring Dig signs up for Spring Dig.
    world.presses(&spring, 7);
    assert_eq!(signed_up(&world, ALEX), ["Spring Dig"]);
    world.presses(&winter, 8);
    assert_eq!(signed_up(&world, STEVE), [WINTER]);
    world.go_to(november(19, 2, 0));
    let over = "**Competition**\nThis competition is over or was cancelled.";
    assert_eq!(world.presses(&winter, 7), over);
    assert_eq!(world.presses("competition:5:join", 7), over);
    assert_eq!(world.presses("competition:x:join", 7), over);
}

// The result of Winter Rush waits up to an hour for Bob's read, and Spring Dig runs already.
#[test]
fn between_two_competitions_without_a_pause_the_commands_act_on_the_one_of_today() {
    for (name, winter_first) in [("sign-up-back-a", true), ("sign-up-back-b", false)] {
        let mut world = World::new(name);
        let mut plans = [
            (WINTER, "2023-11-15", "2023-11-15"),
            ("Spring Dig", "2023-11-16", "2023-11-17"),
        ];
        if !winter_first {
            plans.reverse();
        }
        for (name, first, last) in plans {
            assert_eq!(world.plan(name, first, last), None);
        }
        world.go_to(november(15, 12, 0));
        world.in_game("Bob", "!comp join");
        world.shows.remove(&BOB);
        world.go_to(november(16, 0, 10));
        let line = world.in_game("Bob", "!comp");
        assert!(
            line.starts_with("Nobody has signed up for Spring Dig yet. It ends in 1d 23h."),
            "{line}"
        );
        assert!(world.on_discord("").starts_with("## 🏆 Spring Dig\n"));
        let line = world.in_game("Carl", "!comp join");
        assert_eq!(line, "Carl signed up for Spring Dig. It ends in 1d 23h.");
    }
}

// Steve, who is member 8, signed up in the game before the member list showed him by an old name.
#[test]
fn a_member_behind_an_old_name_can_sign_off_on_discord_and_not_sign_up() {
    let mut world = two_planned("sign-up-old-name");
    world.in_game("Steve", "!comp join");
    world.shows_steve_by_an_old_name();
    let title = |text: &str| format!("**Competition**\n{text}");
    let (join, leave) = (
        button(&world, WINTER, "join"),
        button(&world, WINTER, "leave"),
    );
    assert_eq!(
        world.presses(&leave, 8),
        "**Steve** is no longer signed up for **Winter Rush**."
    );
    let cannot_tell = title(
        "Hybridge can't tell yet whether you are in the guild. Log in to Hypixel, then try again \
         in a few minutes.",
    );
    assert_eq!(world.presses(&join, 8), cannot_tell);
    assert_eq!(signed_up(&world, STEVE), Vec::<String>::new());
}
