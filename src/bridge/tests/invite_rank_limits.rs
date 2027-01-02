use super::invite_ranks::{linked_officer, listed_core};
use super::invites::named;
use super::moderation::{OFFICER, refused_officer, slash_interaction};
use super::*;

const MEMBER_CEILING: u64 = 31;
const VETERAN_CEILING: u64 = 32;
const OFFICER_CEILING: u64 = 33;

fn ceilings() -> Vec<RolePermissions> {
    [
        (MEMBER_CEILING, "Member"),
        (VETERAN_CEILING, "Veteran"),
        (OFFICER_CEILING, "Officer"),
    ]
    .into_iter()
    .map(|(role, rank)| RolePermissions {
        role: NonZeroU64::new(role).unwrap(),
        commands: Vec::new(),
        turned_off: Vec::new(),
        rank_ceiling: Some(rank.into()),
    })
    .collect()
}

fn invite_as(roles: &[u64], rank: &str) -> Event {
    let arguments = ["Steve", rank].iter().map(|&text| text.into()).collect();
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction("t1"),
        name: "invite".into(),
        arguments,
        channel: OTHER_CHANNEL,
        user: OFFICER,
        author: user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        manager: false,
        server: Some(SERVER),
    })
}

#[test]
fn an_officer_gives_ranks_up_to_the_higher_of_their_guild_rank_and_rank_ceiling() {
    let unlinked = || Kept {
        role_permissions: ceilings(),
        ..named()
    };
    let linked = || Kept {
        role_permissions: ceilings(),
        ..linked_officer()
    };
    let no_rank = "You can't give ranks without a guild rank or a role with a rank ceiling.";
    let below_veteran = "You can give at most Veteran.";
    let cases = [
        (
            "guild rank Officer",
            linked(),
            &[OFFICER_ROLE][..],
            "Veteran",
            None,
        ),
        (
            "guild rank Officer",
            linked(),
            &[OFFICER_ROLE],
            "Officer",
            Some(below_veteran),
        ),
        (
            "neither",
            unlinked(),
            &[OFFICER_ROLE],
            "Member",
            Some(no_rank),
        ),
        (
            "neither, default rank",
            unlinked(),
            &[OFFICER_ROLE],
            "",
            None,
        ),
        (
            "ceiling Officer",
            unlinked(),
            &[OFFICER_ROLE, OFFICER_CEILING],
            "Officer",
            None,
        ),
        (
            "guild rank above ceiling",
            linked(),
            &[OFFICER_ROLE, MEMBER_CEILING],
            "Veteran",
            None,
        ),
        (
            "guild rank above ceiling",
            linked(),
            &[OFFICER_ROLE, MEMBER_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        (
            "two ceilings",
            unlinked(),
            &[OFFICER_ROLE, MEMBER_CEILING, VETERAN_CEILING],
            "Veteran",
            None,
        ),
        (
            "two ceilings in the other order",
            unlinked(),
            &[OFFICER_ROLE, VETERAN_CEILING, MEMBER_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        (
            "two ceilings",
            unlinked(),
            &[OFFICER_ROLE, MEMBER_CEILING, VETERAN_CEILING],
            "Officer",
            Some(below_veteran),
        ),
        ("admin", unlinked(), &[ADMIN_ROLE], "Officer", None),
        (
            "the bridge account's own rank",
            unlinked(),
            &[ADMIN_ROLE],
            "Staff",
            Some("The bridge account can only give ranks below its own, Staff."),
        ),
        (
            "unknown rank",
            unlinked(),
            &[ADMIN_ROLE],
            "Elder",
            Some("The guild has no rank named Elder."),
        ),
    ];
    for (label, kept, roles, rank, refusal) in cases {
        let (mut core, now) = listed_core(kept);
        let actions = core.handle(invite_as(roles, rank), now);
        match refusal {
            None => assert_eq!(
                sends_over_time(&mut core, actions, now),
                [Action::SendInGame(format!("g invite {STEVE}"))],
                "{label}: {rank}"
            ),
            Some(text) => assert_eq!(
                actions,
                [
                    refused_officer(text),
                    entry_at(
                        "Invite",
                        text,
                        RED,
                        Some(STEVE),
                        &[("Player", "Steve"), ("By", "<@7>")],
                        13,
                    ),
                ],
                "{label}: {rank}"
            ),
        }
    }
}

fn rank_suggestions(core: &mut Core, typed: &str, now: Instant) -> Vec<Action> {
    let event = Event::Autocomplete(Autocomplete {
        interaction: interaction("a1"),
        command: "invite".into(),
        option: "rank".into(),
        typed: typed.into(),
        server: None,
    });
    core.handle(event, now)
}

fn suggested(ranks: &[&str]) -> Vec<Action> {
    vec![Action::Respond {
        interaction: interaction("a1"),
        response: Response::Suggestions(ranks.iter().map(|&rank| rank.into()).collect()),
    }]
}

#[test]
fn the_rank_option_suggests_the_ranks_below_the_bridge_account() {
    let (mut core, now) = ready_core_with(named());
    let actions = rank_suggestions(&mut core, "", now);
    assert_eq!(without_sends(actions), suggested(&[]));
    let (mut core, now) = listed_core(named());
    assert_eq!(
        rank_suggestions(&mut core, "", now),
        suggested(&["Officer", "Veteran", "Senior Member", "Member"])
    );
    assert_eq!(
        rank_suggestions(&mut core, "MEMB", now),
        suggested(&["Senior Member", "Member"])
    );
}

// The login gives the bridge account's UUID, so its rank needs no answer of the directory.
#[test]
fn the_bridge_account_rank_comes_from_the_uuid_of_its_login() {
    let (mut core, now) = listed_core(Kept::default());
    assert_eq!(
        rank_suggestions(&mut core, "", now),
        suggested(&["Officer", "Veteran", "Senior Member", "Member"])
    );
}
