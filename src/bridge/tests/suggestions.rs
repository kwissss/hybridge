use super::invite_ranks::{linked_officer, listed_core};
use super::members_page::{feed, four_members};
use super::player_links::MOJANG_STEVE;
use super::*;

fn stored(names: &[&str]) -> Kept {
    let rows: Vec<(PlayerUuid, &str, u64)> = (0..names.len())
        .map(|index| player_uuid(&format!("{index:032x}")))
        .zip(names)
        .map(|(uuid, name)| (uuid, *name, 1_600_000_000))
        .collect();
    seen_members(&rows)
}

pub(super) fn typing(command: &str, option: &str, typed: &str) -> Event {
    Event::Autocomplete(Autocomplete {
        interaction: interaction("a1"),
        command: command.into(),
        option: option.into(),
        typed: typed.into(),
        server: None,
    })
}

pub(super) fn suggestions(actions: Vec<Action>) -> Vec<Vec<String>> {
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

// The bridge account is Staff.
#[test]
fn each_rank_option_suggests_the_ranks_below_the_bridge_accounts() {
    let cases = [
        ("", &["Officer", "Veteran", "Senior Member", "Member"][..]),
        ("MEMBER", &["Senior Member", "Member"]),
    ];
    for command in ["invite", "setrank"] {
        for (typed, expected) in cases {
            let (mut core, now) = listed_core(linked_officer());
            let actions = core.handle(typing(command, "rank", typed), now);
            assert_eq!(suggestions(actions), names(expected), "/{command} {typed}");
        }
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
    core.handle(line("Guild > Steve joined."), now);
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    let actions = core.handle(typing("kick", "player", "st"), now);
    assert_eq!(suggestions(actions), names(&["Steve"]));
}

#[test]
fn every_member_in_the_member_list_is_suggested_also_the_offline_ones() {
    let (mut core, now) = ready_core_with(stored(&["Alexander"]));
    let asked = core.handle(typing("kick", "player", "ale"), now);
    assert_eq!(suggestions(asked), names(&["Alexander"]));
    feed(&mut core, four_members(), now + Duration::from_secs(6));
    let actions = core.handle(typing("kick", "player", ""), now + Duration::from_secs(7));
    assert_eq!(suggestions(actions), names(&["Alex", "Bob", "Steve"]));
}

#[test]
fn the_bridge_account_is_not_suggested() {
    let (mut core, now) = ready_core();
    let asked = core.handle(typing("kick", "player", ""), now);
    sends_over_time(&mut core, asked, now);
    feed(&mut core, four_members(), now + Duration::from_secs(6));
    let actions = core.handle(typing("kick", "player", ""), now + Duration::from_secs(7));
    assert_eq!(suggestions(actions), names(&["Alex", "Bob", "Steve"]));
}

#[test]
fn another_server_gets_no_suggestions() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..stored(&["Steve"])
    };
    let (mut core, now) = ready_core_with(kept);
    let on = |server| match typing("kick", "player", "st") {
        Event::Autocomplete(request) => Event::Autocomplete(Autocomplete { server, ..request }),
        event => event,
    };
    let actions = core.handle(on(Some(OTHER_SERVER)), now);
    assert_eq!(
        actions,
        [Action::Respond {
            interaction: interaction("a1"),
            response: Response::Suggestions(Vec::new()),
        }]
    );
    // A DM has no server.
    for server in [Some(SERVER), None] {
        let actions = core.handle(on(server), now);
        assert_eq!(suggestions(actions), names(&["Steve"]), "{server:?}");
    }
}
