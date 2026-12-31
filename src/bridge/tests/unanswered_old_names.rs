// The member list shows the old name of a member who renamed, and Mojang has not told whose that name
// is: its lookup is open, or failed. Then the bridge doesn't ask for the guild data.
use super::join_links::joined_server;
use super::members_page::BRIDGE_ACCOUNT;
use super::name_changes::{mojang_fails, mojang_names_steve};
use super::old_name_bridge::{Bridge, STEVE_ON_DISCORD, TOO_OLD, guild_of, kept};
use super::old_name_roles::NOTHING;
use super::*;

const DAY: u64 = 86_400;

#[test]
fn a_renamed_member_loses_nothing_when_the_lookup_of_the_old_name_fails_after_a_login() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge
        .list(&["OldSteve"])
        .handle(line("Guild > Steve joined."))
        .handle(mojang_names_steve());
    // The control: the login under the new name takes nothing.
    assert_eq!(bridge.lost(STEVE), NOTHING);
    bridge.handle(mojang_fails("oldsteve"));
    assert_eq!(bridge.lost(STEVE), NOTHING);
}

fn rejoins_the_server() -> Event {
    joined_server(SERVER, STEVE_ON_DISCORD, "steve")
}

#[test]
fn a_rejoin_of_the_server_takes_no_roles_while_the_old_name_has_no_answer() {
    for (case, answer) in [("open", None), ("failed", Some(mojang_fails("oldsteve")))] {
        let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
        bridge.list(&["OldSteve"]);
        if let Some(answer) = answer {
            bridge.handle(answer);
        }
        bridge
            .handle(line("Guild > Steve joined."))
            .handle(mojang_names_steve())
            .forget()
            .handle(rejoins_the_server());
        let syncs: Vec<_> = (bridge.syncs_of(STEVE_ON_DISCORD))
            .map(|sync| (&sync.add[..], &sync.remove[..], &sync.reason[..]))
            .collect();
        let reason = "Linked to Steve in Minecraft";
        assert_eq!(syncs, [(&[][..], &[][..], reason)], "{case}");
    }
}

// Steve had the listed name after the stored one, so the change syncs his link at once.
#[test]
fn a_change_from_a_name_older_than_the_listed_one_takes_nothing_after_a_failed_lookup() {
    let start = kept(&[(STEVE, "OlderSteve", DAY)], &[STEVE]);
    let mut bridge = Bridge::new((settings(), start));
    bridge
        .list(&["OldSteve"])
        .handle(mojang_fails("oldsteve"))
        .forget()
        .handle(line("Guild > Steve joined."))
        .handle(mojang_names_steve());
    assert_eq!(bridge.syncs_of(STEVE_ON_DISCORD).count(), 1);
    assert_eq!(bridge.lost(STEVE), NOTHING);
}

#[test]
fn guild_data_without_the_player_takes_the_roles_while_a_listed_name_has_no_answer() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge
        .list_with_old_names(&["OldAlex"])
        .list(&["OldAlex", "OldBob"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, BOB]))
        .handle(discord("Alice", "!seen Steve"))
        .handle(mojang_names_steve());
    assert!(!bridge.loses_the_roles(STEVE_ON_DISCORD));
    bridge.handle(rejoins_the_server());
    assert!(bridge.loses_the_roles(STEVE_ON_DISCORD));
}

#[test]
fn only_with_a_key_does_an_old_name_without_an_answer_keep_the_roles() {
    for (guild_key, failed) in [(false, false), (false, true), (true, false), (true, true)] {
        let settings = settings().with_lookups(false).with_guild_key(guild_key);
        let mut bridge = Bridge::new((settings, kept(&[TOO_OLD], &[])));
        bridge
            .list(&["OldSteve"])
            .handle(line("Guild > Steve joined."))
            .handle(mojang_names_steve());
        if failed {
            bridge.handle(mojang_fails("oldsteve"));
        }
        bridge.handle(rejoins_the_server());
        let case = format!("Guild key {guild_key}, failed {failed}");
        assert_eq!(
            bridge.loses_the_roles(STEVE_ON_DISCORD),
            !guild_key,
            "{case}"
        );
    }
}
