// A guild command to Hypixel has the player's UUID, because Hypixel learns a new name only at the
// player's next login. Its reply can then hold another name than the one that the bridge knows.
use super::approvals::{name_check, press_by};
use super::escaped_officer_names::admin_slash;
use super::members_page::{feed, list_of, listed};
use super::moderation::{
    KICKED, MUTED, officer_slash, press, refused_officer, result_refused, slash_interaction, submit,
};
use super::player_links::directory_knows;
use super::*;

const STEVES_UUID: &str = "8667ba71b85a4004af54457a9734eed7";

// Steve is a Member, and the player directory knows Alex, who is in no guild.
fn guild_core() -> (Core, Instant) {
    let mut kept = ranked_kept();
    kept.player_names.extend(directory_knows(&["Alex"]));
    ranked_core_with(kept)
}

#[test]
fn each_line_about_a_known_player_has_the_uuid() {
    for (command, arguments, sent) in [
        (
            "setrank",
            vec!["Steve", "Officer"],
            "g setrank 8667ba71b85a4004af54457a9734eed7 Officer",
        ),
        (
            "promote",
            vec!["Steve"],
            "g promote 8667ba71b85a4004af54457a9734eed7",
        ),
        (
            "demote",
            vec!["Steve"],
            "g demote 8667ba71b85a4004af54457a9734eed7",
        ),
        (
            "kick",
            vec!["Steve", "spam"],
            "g kick 8667ba71b85a4004af54457a9734eed7 spam",
        ),
        (
            "mute",
            vec!["Steve", "1h"],
            "g mute 8667ba71b85a4004af54457a9734eed7 1h",
        ),
        (
            "unmute",
            vec!["Steve"],
            "g unmute 8667ba71b85a4004af54457a9734eed7",
        ),
        (
            "invite",
            vec!["Alex"],
            "g invite a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0",
        ),
        (
            "accept",
            vec!["Alex"],
            "g accept a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0",
        ),
    ] {
        let (mut core, now) = guild_core();
        let mut actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        // Only the kick asks first.
        actions.extend(core.handle(press("confirm:600", "b1"), now));
        actions.extend(core.handle(submit("Steve"), now));
        assert_eq!(
            sends(actions),
            [Action::SendInGame(sent.into())],
            "{command}"
        );
    }
}

const INVITED_ALEX: &str = "You invited [VIP] Alex to your guild. They have 5 minutes to accept.";

fn runs(core: &mut Core, command: &str, arguments: &[&str], now: Instant) {
    let mut actions = core.handle(admin_slash(command, arguments, "t1"), now);
    actions.extend(core.handle(press("confirm:600", "b1"), now));
    actions.extend(core.handle(submit(arguments[0]), now));
    assert_eq!(sends(actions).len(), 1, "{command}");
}

// The answer to the officer, if the line was the reply.
fn answered(actions: &[Action]) -> Option<String> {
    actions.iter().find_map(|action| match action {
        Action::EditResponse { card, .. } => Some(card_text(card)),
        _ => None,
    })
}

// The member list still has the old name, whose player Mojang has not named yet.
fn old_name_listed() -> (Core, Instant) {
    let (mut core, now) = guild_core();
    let later = now + Duration::from_secs(7 * 3600);
    core.handle(Event::Tick, later);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] OldSteve ●  ", &[true]),
    ]);
    let asked = feed(&mut core, list, later);
    assert!(
        asked.contains(&Action::Fetch(Fetch::UuidOfName("oldsteve".into()))),
        "{asked:?}"
    );
    (core, later + Duration::from_secs(1))
}

// Each reply with the old name of the player, which nobody else has.
#[test]
fn a_reply_with_the_old_name_of_the_player_counts() {
    for (command, arguments, reply, shown) in [
        (
            "kick",
            vec!["Steve", "spam"],
            KICKED,
            "Hybridge kicked **[VIP] Steve** from the guild.",
        ),
        (
            "mute",
            vec!["Steve", "1h"],
            MUTED,
            "Hybridge muted **[VIP] Steve** for 1 hour.",
        ),
        (
            "unmute",
            vec!["Steve"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve",
            "Hybridge unmuted **[VIP] Steve**.",
        ),
        (
            "unmute",
            vec!["Steve"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted Steve!",
            "Hybridge unmuted **Steve**.",
        ),
    ] {
        let (mut core, now) = old_name_listed();
        runs(&mut core, command, &arguments, now);
        let reply = reply.replace("Steve", "OldSteve");
        assert_eq!(
            answered(&core.handle(line(&reply), now)),
            Some(shown.to_string()),
            "{command}"
        );
    }
    for (command, arguments, reply, shown) in [
        (
            "setrank",
            vec!["Steve", "Officer"],
            "[VIP] OldSteve was promoted from Member to Officer",
            "Hybridge promoted **[VIP] Steve** from Member to Officer.",
        ),
        (
            "promote",
            vec!["Steve"],
            "[VIP] OldSteve was promoted from Member to Officer",
            "Hybridge promoted **[VIP] Steve** from Member to Officer.",
        ),
        (
            "demote",
            vec!["Steve"],
            "OldSteve was demoted from Officer to Member",
            "Hybridge demoted **Steve** from Officer to Member.",
        ),
        (
            "accept",
            vec!["Alex"],
            "[VIP] OldAlex joined the guild!",
            "Hybridge accepted **[VIP] Alex** into the guild.",
        ),
    ] {
        let (mut core, now) = guild_core();
        runs(&mut core, command, &arguments, now);
        assert_eq!(
            answered(&core.handle(line(reply), now)),
            Some(shown.to_string()),
            "{command}"
        );
    }
    for (reply, answer) in [
        (
            INVITED_ALEX,
            "Hybridge invited **[VIP] Alex**. They have 5 minutes to accept.",
        ),
        (
            "You sent an offline invite to [VIP] Alex! They will have 5 minutes to accept once they come online!",
            "Hybridge invited **[VIP] Alex**, but they're offline. They have 5 minutes to accept after they log in.",
        ),
        (
            "You sent an offline invite to Alex! They will have 5 minutes to accept once they come online!",
            "Hybridge invited **Alex**, but they're offline. They have 5 minutes to accept after they log in.",
        ),
    ] {
        let (mut core, now) = guild_core();
        runs(&mut core, "invite", &["Alex"], now);
        let reply = reply.replace("Alex", "OldAlex");
        assert_eq!(
            answered(&core.handle(line(&reply), now)),
            Some(answer.to_string())
        );
    }
}

// The command goes on waiting, and takes the reply about its own player after that.
#[test]
fn a_reply_with_the_name_of_another_player_does_not_count() {
    for (command, arguments, other, own, shown) in [
        (
            "accept",
            vec!["Alex"],
            "[VIP] Steve joined the guild!",
            "[VIP] Alex joined the guild!",
            "Hybridge accepted **[VIP] Alex** into the guild.",
        ),
        (
            "promote",
            vec!["Steve"],
            "[VIP] Alex was promoted from Member to Officer",
            "[VIP] Steve was promoted from Member to Officer",
            "Hybridge promoted **[VIP] Steve** from Member to Officer.",
        ),
        (
            "mute",
            vec!["Steve", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted Alex for 1h",
            MUTED,
            "Hybridge muted **[VIP] Steve** for 1 hour.",
        ),
        (
            "mute",
            vec!["Steve", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted the guild chat for 1h",
            MUTED,
            "Hybridge muted **[VIP] Steve** for 1 hour.",
        ),
        // Another officer mutes them in the game.
        (
            "mute",
            vec!["Steve", "1h"],
            "[VIP] Alex has muted OldSteve for 1h",
            MUTED,
            "Hybridge muted **[VIP] Steve** for 1 hour.",
        ),
    ] {
        let (mut core, now) = guild_core();
        runs(&mut core, command, &arguments, now);
        assert_eq!(answered(&core.handle(line(other), now)), None, "{other}");
        assert_eq!(
            answered(&core.handle(line(own), now)),
            Some(shown.to_string()),
            "{other}"
        );
    }
}

fn mojang_fails(name: &str) -> Event {
    fetched_with_limit(Fetch::UuidOfName(name.into()), 503, "", None)
}

// Mojang does not answer for Bob, so only his own command knows his name.
#[test]
fn a_reply_with_the_name_of_another_command_in_flight_goes_to_that_command() {
    let (mut core, now) = guild_core();
    runs(&mut core, "invite", &["Alex"], now);
    let mut second = admin_slash("invite", &["Bob"], "t2");
    if let Event::SlashCommand(slash) = &mut second {
        slash.interaction.id = NonZeroU64::new(601).unwrap();
    }
    core.handle(second, now);
    let queued = core.handle(mojang_fails("bob"), now);
    assert_eq!(
        sends_over_time(&mut core, queued, now),
        [Action::SendInGame("g invite Bob".into())]
    );
    let later = now + Duration::from_secs(5);
    let bob = core.handle(line(&INVITED_ALEX.replace("Alex", "Bob")), later);
    assert_eq!(
        answered(&bob),
        Some("Hybridge invited **[VIP] Bob**. They have 5 minutes to accept.".to_string())
    );
    let alex = core.handle(line(INVITED_ALEX), later);
    assert_eq!(
        answered(&alex),
        Some("Hybridge invited **[VIP] Alex**. They have 5 minutes to accept.".to_string())
    );
}

#[test]
fn a_reply_that_holds_the_uuid_shows_the_name() {
    for uuid in [STEVES_UUID, "8667ba71-b85a-4004-af54-457a9734eed7"] {
        let (mut core, now) = guild_core();
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
        let reply = format!("Can't find a player by the name of '{uuid}'");
        let text = "Can't find a player by the name of 'Steve'";
        let actions = core.handle(line(&reply), now);
        assert_eq!(
            actions,
            [
                result_refused(slash_interaction("t1"), text),
                entry_at(
                    "Mute",
                    text,
                    RED,
                    Some(STEVE),
                    &[("Player", "Steve"), ("By", "<@7>")],
                    3
                ),
            ]
        );
    }
}

// "g kick ", 32 characters for the UUID, and a space leave 215 of the 255 bytes of a line.
#[test]
fn the_longest_reason_of_a_ban_fits_in_the_kick_after_it() {
    let longest = "x".repeat(215);
    let (mut core, now) = guild_core();
    core.handle(officer_slash("ban", &["Steve", &longest], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        sends(core.handle(submit("Steve"), now)),
        [Action::SendInGame(format!(
            "g kick {STEVES_UUID} {longest}"
        ))]
    );
    // The line of a kick has the name while the bridge does not know the UUID of Bob.
    for (command, player) in [("ban", "Steve"), ("kick", "Steve"), ("kick", "Bob")] {
        for (reason, fits) in [(longest.clone(), true), ("x".repeat(216), false)] {
            let (mut core, now) = guild_core();
            let actions = core.handle(admin_slash(command, &[player, &reason], "t1"), now);
            let refusal = refused_officer("The reason is too long.");
            assert_eq!(
                !actions.contains(&refusal),
                fits,
                "{command} {player}: {actions:?}"
            );
        }
    }
}

// The directory finds nobody by a name that is 15 days old.
#[test]
fn the_kick_button_of_a_ban_card_needs_no_lookup_of_the_name() {
    let mut kept = ranked_kept();
    kept.player_names[0].at -= Duration::from_secs(15 * 86_400);
    kept.bans = vec![Ban {
        left_to_officer: true,
        ..super::bans::ban("griefing", None)
    }];
    kept.ban_cards = vec![BanCard {
        uuid: STEVE,
        post: MessageRef {
            channel: OFFICER_CHANNEL,
            message: NonZeroU64::new(5000).unwrap(),
        },
    }];
    let (mut core, now) = ready_core_with(kept);
    core.handle(
        press_by(&format!("ban-kick:{STEVE}"), 7, ADMIN_ROLE, "b1"),
        now,
    );
    core.handle(press("confirm:700", "b2"), now);
    let kicking = core.handle(name_check(700, 800, "m1", "Steve"), now);
    assert_eq!(
        sends(kicking),
        [Action::SendInGame(format!("g kick {STEVES_UUID} griefing"))]
    );
}
