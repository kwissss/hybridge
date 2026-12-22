use std::num::NonZeroU64;

use super::role_sync::{Changes, changes};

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
