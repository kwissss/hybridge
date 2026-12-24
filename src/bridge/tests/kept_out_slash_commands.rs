// A ban or a mute of the linked player keeps what a member types with a slash command out of the
// game, as it keeps their messages out.
use super::auto_links::link;
use super::bans::ban;
use super::interaction_answers::slash_with;
use super::lookups::{
    HYPIXEL_POLARBLUNK, MOJANG_POLARBLUNK, answered, deferred, edited, polarblunk_level, profiles,
    uuid,
};
use super::*;

// The member who uses the slash commands is linked to Steve.
fn linked() -> Kept {
    Kept {
        links: vec![link(7, "Steve")],
        ..knows_steve()
    }
}

// Each ends 600 seconds after the core is settled, which is at wall(3) and 5 seconds after its
// first event, from which the time of a mute counts.
fn kept_out() -> [(&'static str, Kept); 2] {
    let banned = Kept {
        bans: vec![ban("griefing", Some(wall(603)))],
        ..linked()
    };
    let muted = Kept {
        mutes: vec![(STEVE, Duration::from_secs(605))],
        ..linked()
    };
    [("banned", banned), ("muted", muted)]
}

const FUN: [(&str, &str, &str, &str); 2] = [
    (
        "pick",
        "Dungeons, Slayer",
        "Pick",
        "Alice, I pick Dungeons.",
    ),
    (
        "8ball",
        "Will it drop?",
        "8ball",
        "Alice, RNGesus says yes.",
    ),
];

#[test]
fn a_banned_or_muted_members_slash_command_answers_only_on_discord() {
    for channel in [GUILD_CHANNEL, OFFICER_CHANNEL] {
        for (name, argument, title, text) in FUN {
            for (label, kept) in kept_out() {
                let (mut core, now) = settled_core_with(kept);
                let before = now + Duration::from_secs(599);
                let actions = core.handle(slash_with(channel, name, &[argument]), before);
                let label = format!("{label}: /{name} in {channel}");
                let card = reply("t1", answer(title, text, GREEN), false);
                assert!(actions.contains(&card), "{label}: {actions:?}");
                let sent = said(sends_over_time(&mut core, actions, before));
                assert_eq!(sent, [], "{label}");
            }
        }
    }
}

// The member list and other reads of the bridge go on.
fn said(sent: Vec<Action>) -> Vec<Action> {
    (sent.into_iter())
        .filter(|action| {
            matches!(action, Action::SendInGame(line)
                if line.starts_with("gc ") || line.starts_with("oc "))
        })
        .collect()
}

#[test]
fn a_banned_or_muted_members_lookup_answers_only_on_discord() {
    for (label, kept) in kept_out() {
        let (mut core, now) = settled_core_with(kept);
        let asked = core.handle(slash_with(GUILD_CHANNEL, "level", &["PolarBlunk"]), now);
        assert!(asked.contains(&deferred("t1")), "{label}: {asked:?}");
        let mut actions = asked;
        actions.extend(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now));
        let profile = answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK);
        actions.extend(core.handle(profile, now));
        assert!(
            actions.contains(&edited("t1", polarblunk_level())),
            "{label}: {actions:?}"
        );
        assert_eq!(
            said(sends_over_time(&mut core, actions, now)),
            [],
            "{label}"
        );
    }
}

#[test]
fn a_slash_command_shows_in_the_game_again_once_the_ban_or_mute_ends() {
    for (label, kept) in kept_out() {
        let (mut core, now) = settled_core_with(kept);
        let end = now + Duration::from_secs(600);
        let (name, argument, _, text) = FUN[0];
        let actions = core.handle(slash_with(GUILD_CHANNEL, name, &[argument]), end);
        assert_eq!(
            said(sends_over_time(&mut core, actions, end)),
            [gc("Alice: /pick Dungeons, Slayer"), gc(text)],
            "{label}"
        );
    }
}
