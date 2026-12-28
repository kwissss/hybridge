use std::num::NonZeroU64;

use twilight_model::oauth::ApplicationFlags;

use super::linked_members::{LinkedMember, LinkedMembers, before_read, list_is_faster};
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

// A sync that gives 31, takes 34, and sets the nickname Steve, unless the member has 40.
fn steve_sync(server: u64) -> MemberSync {
    MemberSync {
        server: NonZeroU64::new(server),
        member: ids(&[7])[0],
        add: ids(&[31]),
        remove: ids(&[34]),
        nickname: Some("Steve".into()),
        roles_keeping_name: ids(&[40]),
        in_run: false,
        reason: String::new(),
    }
}

// The read of server 800 that found member 7 with these roles and this nickname.
fn read_with(roles: &[u64], nickname: Option<&str>) -> LinkedMembers {
    let steve = LinkedMember {
        roles: ids(roles),
        nickname: nickname.map(Into::into),
    };
    LinkedMembers::from_list(ids(&[800])[0], Ok(vec![(ids(&[7])[0], steve)]))
}

fn as_wanted(nickname: NicknameResult) -> SyncOutcome {
    SyncOutcome::Answered {
        given: vec![(ids(&[31])[0], RoleResult::Done)],
        taken: vec![(ids(&[34])[0], RoleResult::Done)],
        nickname,
    }
}

#[test]
fn a_listed_member_in_sync_needs_no_request_and_any_other_a_read() {
    let done = Some(as_wanted(NicknameResult::Done));
    let kept = Some(as_wanted(NicknameResult::Kept));
    let cases = [
        ("in sync", &[31, 35][..], Some("Steve"), done),
        ("a role that keeps the name", &[31, 40], None, kept),
        ("a missing role", &[35], Some("Steve"), None),
        ("a role to take", &[31, 34], Some("Steve"), None),
        ("another nickname", &[31], None, None),
    ];
    for (case, roles, nickname, expected) in cases {
        let answer = read_with(roles, nickname).answer(&steve_sync(800));
        assert_eq!(answer, expected, "{case}");
    }

    let mut other = steve_sync(800);
    other.member = ids(&[8])[0];
    assert_eq!(read_with(&[31], Some("Steve")).answer(&other), None);
}

#[test]
fn an_entry_serves_one_role_sync() {
    let mut read = read_with(&[31], Some("Steve"));
    assert!(read.answer(&steve_sync(800)).is_some());
    assert_eq!(read.answer(&steve_sync(800)), None);
}

#[test]
fn an_entry_answers_no_role_sync_on_another_server() {
    let mut read = read_with(&[31], Some("Steve"));
    assert_eq!(read.answer(&steve_sync(801)), None);
}

#[test]
fn without_the_intent_or_the_list_every_member_needs_a_read() {
    let intent = ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED;
    assert!(before_read(Ok(intent)).is_none(), "the list is read");
    let without = [
        ("no intent", before_read(Ok(ApplicationFlags::empty()))),
        ("unreadable flags", before_read(Err("no answer".into()))),
        (
            "a failed list",
            Some(LinkedMembers::from_list(
                ids(&[800])[0],
                Err("no answer".into()),
            )),
        ),
    ];
    for (case, read) in without {
        let mut read = read.unwrap_or_else(|| panic!("{case} rules out the list"));
        assert_eq!(read.answer(&steve_sync(800)), None, "{case}");
    }
}

#[test]
fn the_list_is_read_only_when_it_is_faster_than_one_read_for_each_member() {
    let cases = [
        ("a small server", Some(150), 69, true),
        ("a large server", Some(118_500), 69, false),
        ("as many reads as one page takes", Some(999), 5, true),
        ("one read less", Some(999), 4, false),
        ("a full page needs a second one", Some(1000), 9, false),
        ("as many reads as two pages take", Some(1000), 10, true),
        ("no count", None, 69, false),
    ];
    for (case, on_server, linked, expected) in cases {
        assert_eq!(list_is_faster(on_server, linked), expected, "{case}");
    }
}
