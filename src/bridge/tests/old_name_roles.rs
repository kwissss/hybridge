// The member list still shows the old name of a member who renamed, and the bridge cannot tell
// whose it is. The guild data has the UUID of every member, so it shows who really left.
use super::accounts::unlink_slash;
use super::bans::ban;
use super::members_page::BRIDGE_ACCOUNT;
use super::moderation::{officer_slash, slash_interaction};
use super::name_changes::{mojang_fails, mojang_names_steve, role_syncs, synced_roles};
use super::old_name_bridge::{
    Bridge, GUILD_MEMBER, NEW_NAME, Named, STEVE_ON_DISCORD, TOO_OLD, guild_named, guild_of, kept,
    refused_key,
};
use super::role_answers::removed;
use super::roles::{EVENTS, VERIFIED, role};
use super::*;

const DAY: u64 = 86_400;
const HOUR: Duration = Duration::from_secs(3600);

pub(super) const NOTHING: [&str; 0] = [];
const EVERYTHING: [&str; 7] = [
    "roles",
    "save_coleweight",
    "save_given_ranks",
    "save_grace_periods",
    "save_last_seen",
    "save_pending_demotions",
    "save_rank_holds",
];

#[test]
fn a_renamed_member_loses_nothing_while_the_list_has_the_old_name() {
    // Mojang gives no player to a name with a dash, so the bridge does not ask.
    for (case, names, last_seen, listed) in [
        ("an old stored name", &[TOO_OLD][..], &[][..], "OldSteve"),
        ("the new name known first", &[NEW_NAME], &[], "OldSteve"),
        ("a last seen time", &[NEW_NAME], &[STEVE], "OldSteve"),
        ("no stored name", &[], &[], "OldSteve"),
        ("a name with a dash", &[NEW_NAME], &[], "a-b"),
    ] {
        let mut bridge = Bridge::new((settings(), kept(names, last_seen)));
        bridge.list_with_old_names(&[listed]);
        assert_eq!(bridge.lost(STEVE), NOTHING, "{case}, before the guild data");
        assert_eq!(bridge.guild_data_reads(), 1, "{case}");
        // It has another rank than the member list, and gives no role.
        bridge.forget().handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]));
        assert_eq!(bridge.lost(STEVE), NOTHING, "{case}, after the guild data");
        assert_eq!(bridge.syncs_of(STEVE_ON_DISCORD).count(), 0, "{case}");
        bridge.forget().list_with_old_names(&[listed]);
        assert_eq!(bridge.guild_data_reads(), 0, "{case}, within the hour");
        assert_eq!(bridge.lost(STEVE), NOTHING, "{case}, with the next list");
        bridge.list(&["Steve"]).handle(mojang_names_steve());
        assert!(bridge.gets_the_roles(STEVE_ON_DISCORD), "{case}");
    }
}

#[test]
fn an_unlinked_member_keeps_the_rank_hold_while_the_list_has_the_old_name() {
    let start = Kept {
        links: Vec::new(),
        ..kept(&[TOO_OLD], &[])
    };
    let mut bridge = Bridge::new((settings(), start));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]));
    assert_eq!(bridge.lost(STEVE), NOTHING);
}

#[test]
fn a_member_who_left_while_the_bridge_was_offline_loses_everything_with_the_guild_data() {
    for (members, steve, bob) in [
        (&[BRIDGE_ACCOUNT, STEVE][..], &NOTHING[..], &EVERYTHING[..]),
        (&[BRIDGE_ACCOUNT, BOB], &EVERYTHING, &NOTHING),
        // It can show more members than the list has old names.
        (&[BRIDGE_ACCOUNT, STEVE, BOB], &NOTHING, &NOTHING),
    ] {
        let names = [NEW_NAME, (BOB, "Bob", DAY)];
        let mut bridge = Bridge::new((settings(), kept(&names, &[STEVE, BOB])));
        bridge.list_with_old_names(&["OldName"]);
        assert_eq!((bridge.lost(STEVE), bridge.lost(BOB)), (vec![], vec![]));
        bridge.handle(guild_of(members));
        assert_eq!(bridge.lost(STEVE), steve, "{members:?}");
        assert_eq!(bridge.lost(BOB), bob, "{members:?}");
    }
}

#[test]
fn a_list_without_old_names_decides_without_the_guild_data() {
    let bob_has_it = || {
        let body = format!(r#"{{"id":"{BOB}","name":"OldSteve"}}"#);
        fetched(Fetch::UuidOfName("oldsteve".into()), &body)
    };
    let fresh = (STEVE, "OldSteve", DAY);
    for (case, name, answer, member) in [
        ("the stored name is new enough", fresh, None, true),
        ("another player's name", TOO_OLD, Some(bob_has_it()), false),
    ] {
        let mut bridge = Bridge::new((settings(), kept(&[name], &[])));
        bridge.list(&["OldSteve"]);
        if let Some(answer) = answer {
            bridge.handle(answer);
        }
        assert_eq!(bridge.guild_data_reads(), 0, "{case}");
        assert_eq!(bridge.gets_the_roles(STEVE_ON_DISCORD), member, "{case}");
        assert_eq!(bridge.loses_the_roles(STEVE_ON_DISCORD), !member, "{case}");
    }
}

#[test]
fn without_an_api_key_an_old_name_takes_the_roles() {
    let start = (settings().with_lookups(false), kept(&[TOO_OLD], &[]));
    let mut bridge = Bridge::new(start);
    bridge.list_with_old_names(&["OldSteve"]);
    assert!(bridge.loses_the_roles(STEVE_ON_DISCORD));
    assert_eq!(bridge.guild_data_reads(), 0);
}

#[test]
fn an_old_name_reads_the_guild_only_for_the_role_sync() {
    let join_role = || settings().with_join_roles(vec![role(EVENTS)]);
    let verified = || settings().with_verified_role(Some(role(VERIFIED)));
    let nicknames = || settings().with_sync_nicknames(true);
    let may = |manage_roles| {
        bot_access(BotAccess {
            manage_roles,
            manage_nicknames: true,
            ..BotAccess::default()
        })
    };
    for (case, settings, access, reads) in [
        (
            "guild and rank roles",
            synced_roles(settings()),
            may(true),
            1,
        ),
        ("the verified role", verified(), may(true), 1),
        ("a join role", join_role(), may(true), 1),
        ("no Manage Roles", synced_roles(settings()), may(false), 0),
        ("no role", settings(), may(true), 0),
        ("only nickname sync", nicknames(), may(true), 0),
    ] {
        let start = (settings, kept(&[TOO_OLD], &[]));
        let mut bridge = Bridge::with_access(start, access);
        bridge.list_with_old_names(&["OldSteve"]);
        assert_eq!(bridge.guild_data_reads(), reads, "{case}");
    }
}

#[test]
fn after_a_refused_key_no_list_asks_again_for_an_hour() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    for reads in [1, 0, 0, 0] {
        bridge.forget().list_with_old_names(&["OldSteve"]);
        assert_eq!(bridge.guild_data_reads(), reads);
        bridge.handle(refused_key());
        assert_eq!(bridge.lost(STEVE), NOTHING);
    }
    bridge.now += HOUR;
    bridge.forget().list_with_old_names(&["OldSteve"]);
    assert_eq!(bridge.guild_data_reads(), 1);
}

#[test]
fn guild_data_about_another_guild_takes_no_roles() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_named("Another Guild", &[BRIDGE_ACCOUNT, BOB]));
    assert_eq!(bridge.lost(STEVE), NOTHING);
}

// Steve joined after the first guild data, so it lacks him.
#[test]
fn guild_data_from_over_an_hour_before_the_list_takes_no_roles() {
    let mut bridge = Bridge::new((settings(), kept(&[NEW_NAME], &[])));
    bridge
        .list_with_old_names(&["OldBob"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, BOB]))
        .handle(line("[VIP] Steve joined the guild!"))
        .list_with_old_names(&["Steve", "OldBob"]);
    bridge.now += 2 * HOUR;
    let new_name = format!(r#"{{"id":"{STEVE}","name":"NewSteve"}}"#);
    bridge
        .handle(discord("Alice", "!seen NewSteve"))
        .handle(fetched(Fetch::UuidOfName("newsteve".into()), &new_name))
        .forget()
        .list_with_old_names(&["Steve", "OldBob"]);
    assert!(!bridge.loses_the_roles(STEVE_ON_DISCORD));
    assert_eq!(bridge.guild_data_reads(), 1);
    bridge.handle(guild_of(&[BRIDGE_ACCOUNT, BOB]));
    assert!(bridge.loses_the_roles(STEVE_ON_DISCORD));
}

// The line names nobody whom the bridge knows, so only a new list shows who left.
#[test]
fn a_leave_under_an_old_name_reads_the_list_again_and_takes_the_roles() {
    let kick = "[VIP] OldSteve was kicked from the guild by [VIP] Bob!";
    let leave = "[VIP] OldSteve left the guild!";
    for (case, key, guild_data, text, found) in [
        ("a kick", true, true, kick, no_player("oldsteve")),
        ("a leave", true, true, leave, no_player("oldsteve")),
        ("Mojang fails", true, true, leave, mojang_fails("oldsteve")),
        ("no guild data", true, false, kick, no_player("oldsteve")),
        ("no key", false, false, kick, no_player("oldsteve")),
    ] {
        let start = (settings().with_lookups(key), kept(&[TOO_OLD], &[]));
        let mut bridge = Bridge::new(start);
        bridge.list_with_old_names(&["OldSteve"]);
        if guild_data {
            bridge.handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]));
        }
        // The other reads of the login run out.
        bridge.wait(Duration::from_secs(90)).forget();
        bridge.handle(line(text)).handle(found);
        assert!(bridge.reads_the_list(), "{case}");
        bridge.listed(&[]);
        assert!(bridge.loses_the_roles(STEVE_ON_DISCORD), "{case}");
    }
}

#[test]
fn a_kick_under_one_of_two_old_names_takes_the_roles_with_the_next_guild_data() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge
        .list_with_old_names(&["OldSteve", "OldBob"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE, BOB]))
        .handle(line(
            "[VIP] OldSteve was kicked from the guild by [VIP] Bob!",
        ))
        .handle(no_player("oldsteve"))
        .list_with_old_names(&["OldBob"]);
    assert_eq!(bridge.lost(STEVE), NOTHING);
    bridge.now += 6 * HOUR;
    bridge
        .list_with_old_names(&["OldBob"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, BOB]));
    assert!(bridge.loses_the_roles(STEVE_ON_DISCORD));
    assert_eq!(bridge.lost(BOB), NOTHING);
}

// The answers to the lookup of the names of a second list, which are too many for a lookup each.
fn second_lookups() -> [(&'static str, Option<Event>); 3] {
    let names = || Fetch::UuidsOfNames(vec!["oldbob".into(), "oldsteve".into()]);
    [
        ("no player", Some(fetched(names(), "[]"))),
        ("open", None),
        ("failed", Some(fetched_with_limit(names(), 500, "", None))),
    ]
}

// The guild data is from before the second list, whose lookup got this answer.
fn listed_again(names: &[Named], answer: Option<Event>) -> Bridge {
    let mut bridge = Bridge::new((settings(), kept(names, &[])));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .list(&["OldSteve", "OldBob"]);
    if let Some(answer) = answer {
        bridge.handle(answer);
    }
    bridge
}

#[test]
fn a_leave_under_the_new_name_takes_the_roles_at_once() {
    for (case, answer) in second_lookups() {
        let mut bridge = listed_again(&[NEW_NAME], answer);
        bridge
            .forget()
            .handle(line("[VIP] Steve left the guild!"))
            .handle(mojang_names_steve());
        assert!(bridge.loses_the_roles(STEVE_ON_DISCORD), "{case}");
    }
}

#[test]
fn a_rejoin_of_the_server_after_a_login_under_the_new_name_takes_no_roles() {
    let mut first_list = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    first_list.list_with_old_names(&["OldSteve"]);
    let again = second_lookups().map(|(case, answer)| (case, listed_again(&[TOO_OLD], answer)));
    let cases = [("before the guild data", first_list)]
        .into_iter()
        .chain(again);
    for (case, mut bridge) in cases {
        bridge
            .handle(line("Guild > Steve joined."))
            .handle(mojang_names_steve())
            .forget()
            .handle(Event::JoinedServer {
                server: SERVER,
                member: role(STEVE_ON_DISCORD),
                username: "steve".into(),
                bot: false,
            });
        let syncs: Vec<_> = (bridge.syncs_of(STEVE_ON_DISCORD))
            .map(|sync| (&sync.remove[..], &sync.reason[..]))
            .collect();
        assert_eq!(syncs, [(&[][..], "Linked to Steve in Minecraft")], "{case}");
    }
}

// The role is leaving because of an earlier link, and a member in the guild gets it again.
#[test]
fn a_leaving_role_waits_while_the_list_can_show_the_old_name_of_the_linked_member() {
    let start = Kept {
        waiting_role_removals: WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(STEVE_ON_DISCORD), vec![GUILD_MEMBER], Some(ALEX))],
        },
        ..kept(&[TOO_OLD], &[])
    };
    let mut bridge = Bridge::new((settings(), start));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .handle(Event::JoinedServer {
            server: SERVER,
            member: role(STEVE_ON_DISCORD),
            username: "steve".into(),
            bot: false,
        });
    assert!(!bridge.loses_the_roles(STEVE_ON_DISCORD));
}

// The first list syncs every link at once when no listed name waits for Mojang.
#[test]
fn a_renamed_member_keeps_a_join_role_while_the_list_has_the_old_name() {
    for (name, listed) in [(TOO_OLD, "OldSteve"), (NEW_NAME, "a-b")] {
        let start = Kept {
            given_join_roles: vec![(STEVE, role(EVENTS))],
            ..kept(&[name], &[])
        };
        let settings = settings().with_join_roles(vec![role(EVENTS)]);
        let mut bridge = Bridge::new((settings, start));
        bridge
            .list_with_old_names(&[listed])
            .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]));
        assert!(!removed(&bridge.actions, EVENTS), "{listed}");
        bridge.list(&[]);
        assert!(removed(&bridge.actions, EVENTS), "{listed}");
    }
}

// A player outside the guild keeps the verified role, so there it is no join role that has to go.
#[test]
fn the_unlink_of_a_renamed_member_takes_all_the_join_roles() {
    let settings = settings()
        .with_verified_role(Some(role(VERIFIED)))
        .with_join_roles(vec![role(VERIFIED), role(EVENTS)]);
    let start = Kept {
        given_join_roles: vec![(STEVE, role(VERIFIED))],
        ..kept(&[TOO_OLD], &[])
    };
    let mut bridge = Bridge::new((settings, start));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .forget()
        .handle(unlink_slash(STEVE_ON_DISCORD, "", &[]));
    assert!(removed(&bridge.actions, EVENTS));
}

#[test]
fn a_promotion_under_the_old_name_changes_no_role() {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .forget()
        .handle(line("[VIP] OldSteve was promoted from Member to Officer"))
        .handle(no_player("oldsteve"));
    assert_eq!(role_syncs(&bridge.actions), Vec::<&Action>::new());
}

// An officer decides on the kick of a member whom they banned. Hybridge kicks a banned player only
// when they come back.
#[test]
fn a_ban_left_to_an_officer_kicks_no_member_when_the_list_has_the_new_name() {
    let start = Kept {
        bans: vec![Ban {
            left_to_officer: true,
            ..ban("griefing", None)
        }],
        ..kept(&[TOO_OLD], &[])
    };
    let mut bridge = Bridge::new((settings(), start));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .list(&["Steve"])
        .handle(mojang_names_steve());
    let saves = |action: &Action| matches!(action, Action::Save(Part::Bans(_)));
    assert!(!bridge.actions.iter().any(saves));
}

#[test]
fn an_officer_with_a_rank_ceiling_bans_at_once_while_the_list_has_an_old_name() {
    for (case, guild_data) in [
        ("a renamed member", guild_of(&[BRIDGE_ACCOUNT, STEVE])),
        ("a player outside the guild", guild_of(&[BRIDGE_ACCOUNT])),
        ("a refused key", refused_key()),
    ] {
        let start = Kept {
            role_permissions: ranked_kept().role_permissions,
            ..kept(&[NEW_NAME], &[])
        };
        let mut bridge = Bridge::new((settings(), start));
        bridge
            .list_with_old_names(&["OldSteve"])
            .handle(guild_data)
            .forget()
            .handle(officer_slash("ban", &["Steve", "griefing"], "t1"));
        let banned = Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::PrivateCard(answer(
                "Ban",
                "Banned **Steve**. Reason: griefing",
                GREEN,
            )),
        };
        assert_eq!(bridge.actions.first(), Some(&banned), "{case}");
    }
}
