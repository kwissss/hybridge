use super::approvals::{SECOND_OFFICER, audit_of, press_by, told, with_approval};
use super::moderation::{OFFICER, officer_slash};
use super::*;

fn post() -> MessageRef {
    MessageRef {
        channel: OFFICER_CHANNEL,
        message: NonZeroU64::new(5000).unwrap(),
    }
}

fn pending() -> PendingApproval {
    PendingApproval {
        post: post(),
        officer: OFFICER,
        command: "/demote Steve".into(),
        player: "Steve".into(),
    }
}

#[test]
fn the_store_keeps_a_posted_request_until_it_is_answered() {
    let (mut core, now) = ready_core_with(with_approval());
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let posted = Event::ApprovalRequestPosted {
        request: NonZeroU64::new(600).unwrap(),
        message: Some(post()),
    };
    assert_eq!(
        core.handle(posted, now),
        [Action::Save(Part::PendingApprovals(vec![pending()]))]
    );
    let denied = core.handle(
        press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now,
    );
    assert_eq!(
        denied.last(),
        Some(&Action::Save(Part::PendingApprovals(vec![])))
    );
}

// A request does not survive a restart, so the next start ends each one that the store
// kept.
#[test]
fn a_restart_ends_each_kept_request() {
    let mut core = core_from((
        with_approval(),
        Kept {
            pending_approvals: vec![pending()],
            ..Kept::default()
        },
    ));
    assert_eq!(
        core.handle(Event::Tick, Instant::now()),
        [
            Action::EditPost {
                message: post(),
                embed: answer(
                    "Demote",
                    "This request ended, because the bridge restarted.",
                    YELLOW
                ),
            },
            audit_of(
                "Demote",
                "/demote Steve",
                "The bridge restarted, so the request ended.",
                YELLOW
            ),
            told(
                "The bridge restarted, so your request for /demote Steve ended and did not run. \
                 Run the command again if it is still needed."
            ),
            Action::Save(Part::PendingApprovals(vec![])),
        ]
    );
}
