// The role sync reads the guild while the member list shows an old name. Nobody waits for that
// read, so a short failure of Hypixel gets more tries.
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::old_name_bridge::{Bridge, STEVE_ON_DISCORD, TOO_OLD, guild_of, kept};
use super::*;

fn read_failed() -> Event {
    fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None)
}

// The read about Steve's old name went out and failed.
fn after_a_failed_read() -> Bridge {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge.list_with_old_names(&["OldSteve"]);
    assert_eq!(bridge.guild_data_reads(), 1);
    bridge.handle(read_failed()).forget();
    bridge
}

#[test]
fn a_failed_read_of_the_guild_for_the_role_sync_is_tried_again() {
    let mut bridge = after_a_failed_read();
    bridge.wait(Duration::from_secs(29));
    assert_eq!(bridge.guild_data_reads(), 0);
    bridge.wait(Duration::from_secs(1));
    assert_eq!(bridge.guild_data_reads(), 1);
    bridge.handle(guild_of(&[BRIDGE_ACCOUNT, BOB]));
    assert!(bridge.loses_the_roles(STEVE_ON_DISCORD));
}

// A question that somebody waits for takes over the waiting try, and fails at once.
#[test]
fn a_question_that_needs_a_read_that_waits_for_its_next_try_sends_it_at_once() {
    let mut bridge = after_a_failed_read();
    let mut top = slash("top", 7, "t1");
    if let Event::SlashCommand(slash) = &mut top {
        slash.arguments = vec!["week".into()];
    }
    bridge.handle(top);
    assert_eq!(fetches(&bridge.actions), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    bridge.forget().handle(read_failed());
    let answered = |action: &Action| matches!(action, Action::EditResponse { .. });
    assert!(bridge.actions.iter().any(answered), "{:?}", bridge.actions);
}
