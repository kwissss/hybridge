use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::soopy::{asked, soopy_core, steve_types};

#[test]
fn the_dots_that_make_a_repeated_command_new_are_no_argument() {
    let expected = game_answer("!skills PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    for command in [
        "!skills PolarBlunk .........",
        "!skills PolarBlunk ! ...",
        "!skills PolarBlunk.........",
    ] {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{command}");
    }
}

#[test]
fn the_dots_that_make_a_repeated_command_new_do_not_go_to_soopy() {
    for (text, expected) in [
        ("-nw Refraction .........", "Steve: nw Refraction"),
        ("-nw Refraction . !!! ...", "Steve: nw Refraction"),
        ("-nw Refraction.........", "Steve: nw Refraction"),
        ("-nw .........", "Steve: nw"),
        ("-nw.........", "Steve: nw"),
        ("-nw ___", "Steve: nw ___"),
    ] {
        let (mut core, now) = soopy_core();
        let actions = core.handle(steve_types(text), now);
        assert_eq!(asked(&actions), [expected], "{text}");
    }
}
