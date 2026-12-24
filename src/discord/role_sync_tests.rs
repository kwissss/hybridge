use std::num::NonZeroU64;

use super::role_sync::{Changes, RoleJob, changes, role_answer, role_failure};
use crate::bridge::{Event, MemberSync, NicknameResult, RoleResult, SyncOutcome};

fn ids(values: &[u64]) -> Vec<NonZeroU64> {
    values
        .iter()
        .map(|&id| NonZeroU64::new(id).unwrap())
        .collect()
}

#[test]
fn a_member_in_sync_needs_no_call() {
    assert_eq!(
        changes(
            &ids(&[31, 32, 33]),
            Some("Steve"),
            &ids(&[31, 32]),
            &ids(&[34]),
            Some(("Steve", &[]))
        ),
        Changes::default()
    );
}

#[test]
fn only_the_roles_and_the_nickname_that_differ_are_sent() {
    // The member has 31 and 34 and Discord's own name, so 32 is given, 34 is taken, and the
    // nickname is set.
    assert_eq!(
        changes(
            &ids(&[31, 34]),
            None,
            &ids(&[31, 32]),
            &ids(&[33, 34]),
            Some(("Steve", &[]))
        ),
        Changes {
            add: ids(&[32]),
            remove: ids(&[34]),
            nickname: Some("Steve"),
            name_kept: false,
        }
    );
    assert_eq!(
        changes(&ids(&[]), Some("Alex"), &[], &[], Some(("Steve", &[]))),
        Changes {
            nickname: Some("Steve"),
            ..Changes::default()
        }
    );
}

// Discord refuses to rename a member with a role at or above the bot's highest role, so the
// rename does not go, but the roles still change.
#[test]
fn a_role_that_keeps_the_name_holds_back_only_the_rename() {
    assert_eq!(
        changes(
            &ids(&[31, 40]),
            None,
            &ids(&[32]),
            &[],
            Some(("Steve", &ids(&[40, 41])))
        ),
        Changes {
            add: ids(&[32]),
            nickname: None,
            name_kept: true,
            ..Changes::default()
        }
    );
    // A member who already has the nickname needs no rename, so nothing is held back.
    assert_eq!(
        changes(
            &ids(&[40]),
            Some("Steve"),
            &[],
            &[],
            Some(("Steve", &ids(&[40])))
        ),
        Changes::default()
    );
    assert_eq!(
        changes(&ids(&[31]), None, &[], &[], Some(("Steve", &ids(&[40])))),
        Changes {
            nickname: Some("Steve"),
            ..Changes::default()
        }
    );
}

#[test]
fn a_member_who_gets_an_exempt_role_in_the_sync_keeps_their_nickname() {
    assert_eq!(
        changes(
            &ids(&[31]),
            Some("Sir Steve"),
            &ids(&[38]),
            &[],
            Some(("Steve", &ids(&[38])))
        ),
        Changes {
            add: ids(&[38]),
            name_kept: true,
            ..Changes::default()
        }
    );
}

#[test]
fn a_member_who_loses_their_exempt_role_in_the_sync_is_renamed() {
    assert_eq!(
        changes(
            &ids(&[31, 38]),
            Some("Sir Steve"),
            &[],
            &ids(&[38]),
            Some(("Steve", &ids(&[38])))
        ),
        Changes {
            remove: ids(&[38]),
            nickname: Some("Steve"),
            ..Changes::default()
        }
    );
}

// The member already had 31 and lacked 34, so only 32, 33, and 35 needed a call.
#[test]
fn a_role_sync_answers_for_each_role() {
    let [verified, member, officer, plain, events] = [31, 32, 33, 34, 35].map(|id| ids(&[id])[0]);
    let failed = [
        (member, role_failure(Some(403))),
        (officer, role_failure(Some(500))),
        (events, role_failure(None)),
    ];
    assert_eq!(
        role_answer(
            &[verified, member],
            &[officer, plain, events],
            &failed,
            NicknameResult::Kept
        ),
        SyncOutcome::Answered {
            given: vec![(verified, RoleResult::Done), (member, RoleResult::Refused)],
            taken: vec![
                (officer, RoleResult::Failed),
                (plain, RoleResult::Done),
                (events, RoleResult::Failed),
            ],
            nickname: NicknameResult::Kept,
        }
    );
}

#[test]
fn a_lost_role_sync_answers_failed_for_every_role() {
    let [verified, plain] = [31, 34].map(|id| ids(&[id])[0]);
    let lost = |nickname| {
        RoleJob::Sync(MemberSync {
            server: None,
            member: ids(&[7])[0],
            add: vec![verified],
            remove: vec![plain],
            nickname,
            roles_keeping_name: vec![],
            in_run: false,
            reason: String::new(),
        })
        .failed()
    };
    let answer = |nickname| Event::MemberSynced {
        server: None,
        member: ids(&[7])[0],
        in_run: false,
        outcome: SyncOutcome::Answered {
            given: vec![(verified, RoleResult::Failed)],
            taken: vec![(plain, RoleResult::Failed)],
            nickname,
        },
    };
    assert_eq!(lost(Some("Steve".into())), answer(NicknameResult::Failed));
    assert_eq!(lost(None), answer(NicknameResult::Done));
}
