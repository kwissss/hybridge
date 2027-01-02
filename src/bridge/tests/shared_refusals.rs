// The refusals that every command shares: a missing right, a use that comes too soon, and a lost
// connection.
use super::bans::ban;
use super::member_card_buttons::{officer_presses, steve_picked};
use super::moderation::{modal_interaction, officer_slash, press, submit};
use super::*;

const OFFLINE: &str = "The bridge is not connected to Hypixel.";

fn asks(name: &str, arguments: &[&str], roles: &[u64]) -> Event {
    let mut event = slash_with_roles(name, 7, "t1", roles);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = arguments.iter().map(|&argument| argument.into()).collect();
    }
    event
}

fn refused(card: Card) -> Action {
    reply("t1", card, true)
}

// The page turned the command off for the officer role.
fn turned_off(command: &str) -> Kept {
    Kept {
        role_permissions: vec![RolePermissions {
            role: NonZeroU64::new(OFFICER_ROLE).unwrap(),
            commands: Vec::new(),
            turned_off: vec![command.into()],
            rank_ceiling: None,
        }],
        ..knows_steve()
    }
}

fn is_audited(actions: &[Action], text: &str) -> bool {
    actions.iter().any(|action| {
        matches!(action, Action::Audit { card, .. }
            if card.sections.iter().any(|section| section.contains(text)))
    })
}

#[test]
fn a_command_without_the_right_names_who_can_use_it() {
    let raw = settings().with_raw_commands(true);
    for (name, arguments, roles, who) in [
        ("mute", &["Steve", "1h"][..], &[][..], "officers"),
        ("ban", &["Steve"], &[], "officers"),
        ("history", &[], &[], "officers"),
        ("reconnect", &[], &[OFFICER_ROLE], "admins"),
        ("raw", &["g online"], &[OFFICER_ROLE], "admins"),
    ] {
        let (mut core, now) = settled_core_with(raw.clone());
        let actions = core.handle(asks(name, arguments, roles), now);
        let card = refused_card(&format!("Only {who} can use `/{name}`."));
        assert_eq!(actions[0], refused(card), "{name}");
        // The entry of an officer action keeps its words.
        if let [_, entry] = &actions[..] {
            let text = format!("Only {who} can use /{name}.");
            assert!(is_audited(std::slice::from_ref(entry), &text), "{entry:?}");
        }
    }

    let (mut core, now) = settled_core_with(turned_off("mute"));
    let actions = core.handle(asks("mute", &["Steve", "1h"], &[OFFICER_ROLE]), now);
    assert_eq!(
        actions[0],
        refused(refused_card("Your roles can't use `/mute`."))
    );
}

#[test]
fn a_command_that_comes_too_soon_asks_for_a_few_seconds() {
    for (name, roles) in [
        ("online", &[][..]),
        ("nextrank", &[]),
        ("history", &[OFFICER_ROLE]),
        ("reconnect", &[ADMIN_ROLE]),
    ] {
        let (mut core, now) = settled_core();
        core.handle(asks(name, &[], roles), now);
        let again = core.handle(asks(name, &[], roles), now);
        assert_eq!(again, [refused(too_soon(name))], "{name}");
    }
}

#[test]
fn a_command_without_a_connection_says_that_it_did_not_run() {
    let raw = settings().with_raw_commands(true);
    for (name, arguments, roles, private, audited) in [
        ("quest", &[][..], &[][..], true, false),
        ("online", &[""], &[], false, false),
        ("boop", &["Alex"], &[], false, false),
        ("mute", &["Steve", "1h"], &[OFFICER_ROLE], true, true),
        ("history", &[], &[OFFICER_ROLE], true, false),
        ("raw", &["g online"], &[ADMIN_ROLE], true, true),
    ] {
        let (mut core, now) = settled_core_with(raw.clone());
        core.handle(Event::Disconnected(Side::Minecraft), now);
        let actions = core.handle(asks(name, arguments, roles), now);
        assert_eq!(actions[0], reply("t1", not_connected(name), private));
        assert_eq!(is_audited(&actions, OFFLINE), audited, "{name}");
    }
}

#[test]
fn a_command_that_waits_when_the_connection_goes_says_that_it_did_not_run() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    // Another line went out just now, so the command waits.
    core.handle(discord_with_id(1, "one"), now);
    core.handle(asks("mute", &["Steve", "1h"], &[OFFICER_ROLE]), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let actions = core.handle(Event::Tick, now + Duration::from_secs(15));
    let shown = Action::EditResponse {
        interaction: interaction("t1"),
        card: not_connected("mute"),
    };
    assert!(actions.contains(&shown), "{actions:?}");
    assert!(is_audited(&actions, OFFLINE), "{actions:?}");
}

#[test]
fn a_name_typed_after_the_connection_went_says_that_the_kick_did_not_run() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let actions = core.handle(submit("Steve"), now);
    let shown = Action::Respond {
        interaction: modal_interaction(),
        response: Response::PrivateCard(not_connected("kick")),
    };
    assert_eq!(actions[0], shown);
    assert!(is_audited(&actions, OFFLINE), "{actions:?}");
}

#[test]
fn the_card_of_a_member_shows_a_lost_connection_in_two_lines() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    core.handle(Event::Disconnected(Side::Minecraft), later);
    let pressed = officer_presses(&mut core, "promote", later);
    let text = panel::text(panel::panel_of(&pressed));
    let line = shown_text(&not_connected("promote"));
    assert!(text.ends_with(&format!("\n{line}")), "{text}");
}

#[test]
fn the_ban_list_refuses_as_the_command_does() {
    let (mut core, now) = settled_core_with(Kept {
        bans: vec![ban("griefing", None)],
        ..turned_off("unban")
    });
    bans::open_page(&mut core, now);
    let remove = bans::officer(&format!("bans:remove:{STEVE}"), &[], "b1");
    assert_eq!(
        core.handle(remove, now),
        [Action::Respond {
            interaction: bans::press_interaction("b1"),
            response: Response::PrivateCard(refused_card("Your roles can't use `/unban`.")),
        }]
    );
}

#[test]
fn a_refusal_of_a_player_command_has_no_title_and_keeps_its_line_in_the_game() {
    let without_key = || settings().with_auto_ranks(true).with_lookups(false);
    let text = "Automatic ranks need a Hypixel key. The person who hosts the bridge can set one.";
    let (mut core, now) = ready_core_with(without_key());
    let refusal = core.handle(asks("nextrank", &[], &[]), now);
    assert_eq!(refusal, [reply("t1", refused_card(text), false)]);

    let (mut core, now) = ready_core_with((without_key(), knows_steve()));
    let actions = core.handle(line("Guild > Steve: !nextrank"), now);
    let said = shown_over_time(&mut core, actions, now);
    assert!(
        said.contains(&Action::SendInGame(format!("gc {text}"))),
        "{said:?}"
    );
}
