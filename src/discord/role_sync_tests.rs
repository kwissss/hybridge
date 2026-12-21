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
            Some("Steve")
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
            Some("Steve")
        ),
        Changes {
            add: ids(&[32]),
            remove: ids(&[34]),
            nickname: Some("Steve"),
        }
    );
    assert_eq!(
        changes(&ids(&[]), Some("Alex"), &[], &[], Some("Steve")),
        Changes {
            nickname: Some("Steve"),
            ..Changes::default()
        }
    );
}
