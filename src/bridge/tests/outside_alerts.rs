// What the alert about a bridge account outside a guild, or in a new one, says with the names that
// the bridge knows.
use super::account_leaves::{LEFT, outside_alert, outside_with};
use super::*;

const REFUSED: &str = "You must be in a guild to use this command!";

// An account that was in a guild before. The database has the guild of its last member list.
fn started(guild: Option<&str>, name: Option<&str>) -> (Core, Instant) {
    let kept_guild = guild.map(|name| KeptGuild {
        name: name.into(),
        ..KeptGuild::default()
    });
    let kept = Kept {
        been_in_guild: true,
        kept_guild,
        ..Kept::default()
    };
    let mut core = core_from((settings(), kept));
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    if let Some(name) = name {
        core.handle(account_login(name), now);
    }
    core.handle(Event::Connected(Side::Minecraft), now);
    (core, now)
}

#[test]
fn the_kept_guild_stands_in_for_the_one_that_hypixel_did_not_show_yet() {
    let (mut core, now) = started(Some("Quiet Harbor Lanterns"), Some("Steve"));
    let left = core.handle(line(LEFT), now);
    let expected = outside_alert("Steve", Some("Quiet Harbor Lanterns"), 0);
    assert!(left.contains(&expected), "{left:?}");
}

#[test]
fn without_a_guild_the_alert_shows_only_the_way_in_the_game() {
    let (mut core, now) = started(None, Some("Steve"));
    let left = core.handle(line(LEFT), now);
    assert!(left.contains(&outside_alert("Steve", None, 0)), "{left:?}");
}

#[test]
fn without_the_name_of_the_account_a_placeholder_stands_in_its_place() {
    let (mut core, now) = started(Some("Quiet Harbor Lanterns"), None);
    let left = core.handle(line(LEFT), now);
    let expected = outside_alert("<bridge account>", Some("Quiet Harbor Lanterns"), 0);
    assert!(left.contains(&expected), "{left:?}");
}

// It accepts its first invitation by itself.
#[test]
fn an_account_that_was_never_in_a_guild_gets_no_step_to_press_accept() {
    let (mut core, now) = ready_core();
    let outside = core.handle(line(REFUSED), now);
    let to_do = "Invite the account in the game.\n```\n/g invite TIDEWATERRRRRRRR\n```";
    assert!(outside.contains(&outside_with(to_do, 2)), "{outside:?}");
}

// Without its own join line, the name of the guild can be the one that it left.
#[test]
fn a_join_without_its_line_names_the_account() {
    let (mut core, now) = settled_core();
    core.handle(line(LEFT), now);
    let later = now + Duration::from_secs(400);
    core.handle(Event::Tick, later);
    let listed = feed_online_list(&mut core, later);
    let joined = bridge_alert(
        AlertKind::AccountJoined,
        "Bridge account joined a guild",
        GREEN,
        &[("Account", "TIDEWATERRRRRRRR")],
        403,
    );
    assert!(listed.contains(&joined), "{listed:?}");
}
