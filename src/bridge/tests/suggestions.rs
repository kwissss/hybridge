use super::auto_links::MOJANG_STEVE;
use super::*;

fn stored(names: &[&str]) -> Settings {
    Settings {
        last_seen: names
            .iter()
            .enumerate()
            .map(|(index, name)| Seen {
                uuid: format!("uuid{index}"),
                name: (*name).into(),
                at: std::time::UNIX_EPOCH + Duration::from_secs(1_600_000_000),
            })
            .collect(),
        ..settings()
    }
}

fn typing(command: &str, option: &str, typed: &str) -> Event {
    Event::Autocomplete(Autocomplete {
        interaction: interaction("a1"),
        command: command.into(),
        option: option.into(),
        typed: typed.into(),
    })
}

fn suggestions(actions: Vec<Action>) -> Vec<Vec<String>> {
    actions
        .into_iter()
        .filter_map(|action| match action {
            Action::Respond {
                response: Response::Suggestions(names),
                ..
            } => Some(names),
            _ => None,
        })
        .collect()
}

fn names(names: &[&str]) -> Vec<Vec<String>> {
    vec![names.iter().map(|&name| name.into()).collect()]
}

#[test]
fn names_that_start_with_the_typed_text_come_before_names_that_contain_it() {
    let (mut core, now) = ready_core_with(stored(&["xXsteveXx", "Alex", "Steve", "stella"]));
    let actions = core.handle(typing("kick", "player", "STE"), now);
    assert_eq!(
        suggestions(actions),
        names(&["stella", "Steve", "xXsteveXx"])
    );
}

#[test]
fn the_player_option_of_each_command_on_a_guild_member_suggests_names() {
    let cases = [
        ("kick", "player", &["Alex", "Steve"][..]),
        ("mute", "player", &["Alex", "Steve"]),
        ("unmute", "player", &["Alex", "Steve"]),
        ("promote", "player", &["Alex", "Steve"]),
        ("demote", "player", &["Alex", "Steve"]),
        ("setrank", "player", &["Alex", "Steve"]),
        ("member", "player", &["Alex", "Steve"]),
        ("ban", "player", &["Alex", "Steve"]),
        // Other options and players outside the guild get no names.
        ("kick", "reason", &[]),
        ("setrank", "rank", &[]),
        ("invite", "player", &[]),
        ("unknown", "player", &[]),
    ];
    for (command, option, expected) in cases {
        let (mut core, now) = ready_core_with(stored(&["Steve", "Alex"]));
        let actions = core.handle(typing(command, option, ""), now);
        assert_eq!(suggestions(actions), names(expected), "/{command} {option}");
    }
}

#[test]
fn without_a_stored_member_list_nothing_is_suggested() {
    let (mut core, now) = ready_core();
    let actions = core.handle(typing("kick", "player", "St"), now);
    assert_eq!(suggestions(actions), names(&[]));
}

#[test]
fn discord_shows_at_most_25_names() {
    let stored_names: Vec<String> = (10..40).map(|number| format!("Player{number}")).collect();
    let stored_names: Vec<&str> = stored_names.iter().map(String::as_str).collect();
    let (mut core, now) = ready_core_with(stored(&stored_names));
    let actions = core.handle(typing("kick", "player", "player"), now);
    assert_eq!(suggestions(actions), names(&stored_names[..25]));
}

#[test]
fn a_member_seen_since_the_start_is_suggested() {
    let (mut core, now) = ready_core();
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now);
    let actions = core.handle(typing("kick", "player", "st"), now);
    assert_eq!(suggestions(actions), names(&["Steve"]));
}
