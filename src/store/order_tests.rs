use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::player_uuid;
use crate::bridge::{
    Ban, DailyLimit, Departure, Invite, JoinDate, LimitUse, MessageRef, PendingApproval, RankRule,
    Refusal, RolePermissions, Seen, WaitingRemovals,
};

fn uuid(n: u64) -> PlayerUuid {
    player_uuid(&format!("{n:032x}"))
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

// VACUUM may give the rows of a table without an INTEGER PRIMARY KEY other rowids, here in the
// reverse order.
fn renumber(folder: &Folder) {
    let connection = Connection::open(folder.database()).unwrap();
    for table in [
        "link_refusals",
        "mutes",
        "last_seen",
        "bans",
        "limit_uses",
        "join_dates",
        "departures",
        "approvals",
        "role_commands",
        "given_join_roles",
        "waiting_role_removals",
        "rank_rules",
        "invites",
    ] {
        connection
            .execute_batch(&format!("UPDATE {table} SET rowid = -rowid"))
            .unwrap();
    }
}

#[test]
fn rows_load_in_their_saved_order_whatever_their_rowids() {
    let folder = Folder::new("order");
    let store = Store::open(&folder.database()).unwrap();
    let refusals: Vec<Refusal> = [2, 1]
        .map(|n| Refusal {
            uuid: uuid(n),
            member: member(n),
            named: None,
        })
        .into();
    let mutes = vec![
        (uuid(2), Duration::from_secs(60)),
        (uuid(1), Duration::from_secs(60)),
    ];
    let seen: Vec<Seen> = [1, 2]
        .map(|n| Seen {
            uuid: uuid(n),
            at: at(n),
        })
        .into();
    let bans: Vec<Ban> = [2, 1]
        .map(|n| Ban {
            uuid: uuid(n),
            reason: String::new(),
            officer: member(1),
            at: at(n),
            until: None,
            left_to_officer: false,
        })
        .into();
    let uses: Vec<LimitUse> = [DailyLimit::Mute, DailyLimit::Kick]
        .map(|limit| LimitUse {
            officer: member(1),
            limit,
            at: at(5),
        })
        .into();
    let dates: Vec<JoinDate> = [1, 2]
        .map(|n| JoinDate {
            uuid: uuid(n),
            joined: at(n),
            celebrated: None,
        })
        .into();
    let departures: Vec<Departure> = [2, 1]
        .map(|n| Departure {
            uuid: uuid(n),
            at: at(5),
            kick: None,
        })
        .into();
    let approvals: Vec<PendingApproval> = [2, 1]
        .map(|n| PendingApproval {
            post: MessageRef {
                channel: member(1),
                message: member(n),
            },
            officer: member(1),
            command: "/kick Steve".into(),
            player_uuid: None,
        })
        .into();
    let roles = vec![RolePermissions {
        role: member(1),
        commands: vec!["mute".into(), "kick".into()],
        turned_off: Vec::new(),
        rank_ceiling: None,
    }];
    let given = vec![(uuid(2), member(1)), (uuid(1), member(1))];
    let waiting = WaitingRemovals {
        dropped: vec![member(2), member(1)],
        members: vec![
            (member(2), vec![member(2), member(1)], Some(uuid(2))),
            (member(1), vec![member(1)], None),
        ],
    };
    let rules: Vec<RankRule> = ["Member", "Elite"]
        .map(|rank| RankRule {
            rank: rank.into(),
            experience: None,
            days: Some(7),
            ..RankRule::default()
        })
        .into();
    let invites: Vec<Invite> = [2, 1]
        .map(|n| Invite {
            uuid: uuid(n),
            officer: member(1),
            rank: None,
            left: Duration::from_secs(60),
        })
        .into();
    for part in [
        Part::LinkRefusals(refusals.clone()),
        Part::Mutes(mutes.clone()),
        Part::LastSeen(RowChanges {
            written: seen.clone(),
            removed: Vec::new(),
        }),
        Part::Bans(bans.clone()),
        Part::LimitUses(uses.clone()),
        Part::JoinDates(dates.clone()),
        Part::Departures(departures.clone()),
        Part::PendingApprovals(approvals.clone()),
        Part::RolePermissions(roles.clone()),
        Part::GivenJoinRoles(given.clone()),
        Part::WaitingRoleRemovals(waiting.clone()),
        Part::RankRules(rules.clone()),
        Part::Invites(invites.clone()),
    ] {
        save(&store, part);
    }
    drop(store);
    renumber(&folder);
    let kept = kept(&Store::open(&folder.database()).unwrap());
    assert_eq!(kept.link_refusals, refusals);
    assert_eq!(kept.mutes, mutes);
    // The core keeps the last seen times and the join dates by UUID.
    assert_eq!(kept.last_seen, seen);
    assert_eq!(kept.bans, bans);
    assert_eq!(kept.limit_uses, uses);
    assert_eq!(kept.join_dates, dates);
    assert_eq!(kept.departures, departures);
    assert_eq!(kept.pending_approvals, approvals);
    assert_eq!(kept.role_permissions, roles);
    assert_eq!(kept.given_join_roles, given);
    assert_eq!(kept.waiting_role_removals, waiting);
    assert_eq!(kept.rank_rules, rules);
    assert_eq!(kept.invites, invites);
}
