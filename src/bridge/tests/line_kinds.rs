use super::*;

#[test]
fn the_core_names_the_kind_of_the_line_that_it_handled() {
    let cases = [
        ("Guild > [VIP] Steve [Member]: hi", "guild_chat"),
        ("Officer > [VIP] Steve [Officer]: hi", "officer_chat"),
        (
            "[VIP] Steve was promoted from Member to Officer",
            "promoted",
        ),
        (
            "[MVP+] Alex transferred Guild Master rank to [MVP+] Steve",
            "transferred",
        ),
        (
            "-----------------------------------------------------",
            "boundary",
        ),
        ("[MVP+] Lanternmoth joined the lobby!", "other"),
        ("", "empty"),
    ];
    for (text, kind) in cases {
        let (mut core, now) = ready_core();
        let (_, note) = core.handle_traced(line(text), now);
        assert_eq!(note.received, Some(kind), "{text}");
    }
}

#[test]
fn an_event_that_is_no_line_has_no_line_kind() {
    let (mut core, now) = ready_core();
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let (_, note) = core.handle_traced(Event::Tick, now);
    assert_eq!(note.received, None);
}
