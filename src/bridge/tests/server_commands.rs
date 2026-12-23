use super::panel::{member_press, panel_press};
use super::*;

fn command_changes(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SetCommands { .. }))
        .collect()
}

fn shown(server: NonZeroU64) -> Action {
    Action::SetCommands {
        server,
        shown: true,
        raw: false,
    }
}

fn hidden(server: NonZeroU64) -> Action {
    Action::SetCommands {
        server,
        shown: false,
        raw: false,
    }
}

// The adapter sends the access of each server that the bot is in at the start.
fn seen(server: NonZeroU64) -> Event {
    access_on(server, BotAccess::default())
}

#[test]
fn before_the_bridge_server_is_known_every_server_gets_the_commands_once() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    assert_eq!(
        command_changes(core.handle(seen(SERVER), now)),
        [shown(SERVER)]
    );
    assert_eq!(
        command_changes(core.handle(seen(OTHER_SERVER), now)),
        [shown(OTHER_SERVER)]
    );
    // Each change on a server sends its access again.
    assert_eq!(command_changes(core.handle(seen(SERVER), now)), []);
}

#[test]
fn a_known_bridge_server_alone_has_the_commands() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    };
    let from_kept = core_from((settings().with_guild_channel(None), kept));
    let from_variable = core_from(
        settings()
            .with_guild_channel(None)
            .with_server(Some(SERVER)),
    );
    for mut core in [from_kept, from_variable] {
        let now = Instant::now();
        assert_eq!(
            command_changes(core.handle(seen(OTHER_SERVER), now)),
            [hidden(OTHER_SERVER)]
        );
        assert_eq!(
            command_changes(core.handle(seen(SERVER), now)),
            [shown(SERVER)]
        );
        assert_eq!(command_changes(core.handle(seen(OTHER_SERVER), now)), []);
    }
}

// The guild channel names the bridge server once the access of its server lists it.
#[test]
fn a_guild_channel_takes_the_commands_to_its_server() {
    let mut core = core_from(settings());
    let now = Instant::now();
    assert_eq!(
        command_changes(core.handle(seen(OTHER_SERVER), now)),
        [shown(OTHER_SERVER)]
    );
    assert_eq!(
        command_changes(core.handle(bot_access(BotAccess::default()), now)),
        [shown(SERVER), hidden(OTHER_SERVER)]
    );
}

#[test]
fn the_first_config_takes_the_commands_from_the_other_servers() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    core.handle(seen(SERVER), now);
    core.handle(seen(OTHER_SERVER), now);
    let opened = core.handle(member_press("open:overview", &[], &[], true, "t1"), now);
    assert_eq!(command_changes(opened), [hidden(OTHER_SERVER)]);
}

#[test]
fn a_move_gives_the_commands_back_to_every_server() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with(kept);
    core.handle(seen(SERVER), now);
    core.handle(seen(OTHER_SERVER), now);
    core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(panel_press("area:bridge_topic", &[], "b1"), now);
    core.handle(panel_press("move:server", &[], "b2"), now);
    let moved = core.handle(panel_press("confirm_move:server", &[], "b3"), now);
    assert_eq!(command_changes(moved), [shown(OTHER_SERVER)]);
}

#[test]
fn removal_from_the_bridge_server_gives_the_commands_back_to_every_server() {
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..Kept::default()
    };
    let mut core = core_from((settings().with_guild_channel(None), kept));
    let now = Instant::now();
    core.handle(seen(SERVER), now);
    core.handle(seen(OTHER_SERVER), now);
    assert_eq!(
        command_changes(core.handle(Event::RemovedFromServer(SERVER), now)),
        [shown(OTHER_SERVER)]
    );
    // The bot is back, so its server alone has the commands again.
    assert_eq!(
        command_changes(core.handle(seen(SERVER), now)),
        [shown(SERVER), hidden(OTHER_SERVER)]
    );
}

// Another call at once would fail the same way, so the next access of the server tries again.
#[test]
fn a_failed_call_is_made_again_at_the_next_access_of_its_server() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    core.handle(seen(SERVER), now);
    core.handle(seen(OTHER_SERVER), now);
    let failed = Event::CommandsFailed {
        server: SERVER,
        shown: true,
    };
    assert_eq!(command_changes(core.handle(failed, now)), []);
    assert_eq!(command_changes(core.handle(seen(OTHER_SERVER), now)), []);
    assert_eq!(
        command_changes(core.handle(seen(SERVER), now)),
        [shown(SERVER)]
    );
    assert_eq!(command_changes(core.handle(seen(SERVER), now)), []);
}

#[test]
fn the_failure_of_a_replaced_call_changes_nothing() {
    let mut core = core_from(settings().with_guild_channel(None));
    let now = Instant::now();
    core.handle(seen(SERVER), now);
    core.handle(seen(OTHER_SERVER), now);
    core.handle(member_press("open:overview", &[], &[], true, "t1"), now);
    let failed = Event::CommandsFailed {
        server: OTHER_SERVER,
        shown: true,
    };
    assert_eq!(command_changes(core.handle(failed, now)), []);
    assert_eq!(command_changes(core.handle(seen(OTHER_SERVER), now)), []);
}
