use super::approvals::{SECOND_OFFICER, kick_with_name_check, press_by, told, with_approval};
use super::head_emojis::{head, listed};
use super::moderation::{OFFICER, officer_slash, refused};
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
        player_uuid: Some(STEVE),
    }
}

#[test]
fn the_store_keeps_a_posted_request_until_it_is_answered() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(
        core.handle(posted(&asked, Some(post())), now),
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
// kept. Steve took the name Stevie after the request.
#[test]
fn a_restart_ends_each_kept_request() {
    let mut core = core_from((
        with_approval(),
        Kept {
            pending_approvals: vec![pending()],
            ..seen_members(&[(STEVE, "Stevie", 1_700_000_000)])
        },
    ));
    assert_eq!(
        core.handle(Event::Tick, Instant::now()),
        [
            Action::EditMessage {
                message: post(),
                card: answer(
                    "Demote",
                    "This request ended, because the bridge restarted.",
                    YELLOW
                ),
                enabled: true
            },
            entry_at(
                "Demote",
                "The bridge restarted, so the request ended.",
                YELLOW,
                Some(STEVE),
                &[("Player", "Stevie"), ("By", "<@7>")],
                0
            ),
            told(
                "The bridge restarted, so your request for /demote Steve ended and did not run. \
                 Run the command again if it is still needed."
            ),
            Action::Save(Part::PendingApprovals(vec![])),
        ]
    );
}

// The player directory knows Steve but not Bob at the request.
#[test]
fn a_request_keeps_the_players_uuid_only_when_the_directory_knows_the_name() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    let asked = kick_with_name_check(&mut core, "Bob", 600, now);
    assert_eq!(
        core.handle(posted(&asked, Some(post())), now),
        [Action::Save(Part::PendingApprovals(vec![
            PendingApproval {
                post: post(),
                officer: OFFICER,
                command: "/kick Bob spam".into(),
                player_uuid: None,
            }
        ]))]
    );
}

// Without a UUID, the entry can only show the command as the officer wrote it.
#[test]
fn the_restart_entry_of_a_request_without_a_uuid_shows_the_command() {
    let mut core = core_from((
        with_approval(),
        Kept {
            pending_approvals: vec![PendingApproval {
                command: "/kick Bob spam".into(),
                player_uuid: None,
                ..pending()
            }],
            ..Kept::default()
        },
    ));
    let actions = core.handle(Event::Tick, Instant::now());
    assert!(
        actions.contains(&entry_at(
            "Kick",
            "The bridge restarted, so the request ended.",
            YELLOW,
            None,
            &[("By", "<@7>"), ("Command", "/kick Bob spam")],
            0
        )),
        "{actions:?}"
    );
}

#[test]
fn the_restart_dm_shows_the_head_of_a_kept_uuid_and_none_without_one() {
    let without = PendingApproval {
        post: MessageRef {
            channel: OFFICER_CHANNEL,
            message: NonZeroU64::new(5001).unwrap(),
        },
        command: "/kick Bob spam".into(),
        player_uuid: None,
        ..pending()
    };
    let mut core = core_from((
        with_approval(),
        Kept {
            pending_approvals: vec![pending(), without],
            ..Kept::default()
        },
    ));
    let actions = core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    let dms: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::DirectMessage { .. }))
        .collect();
    assert_eq!(
        dms,
        [
            &told(&format!(
                "{}The bridge restarted, so your request for /demote Steve ended and did not \
                 run. Run the command again if it is still needed.",
                head(STEVE, 77)
            )),
            &told(
                "The bridge restarted, so your request for /kick Bob spam ended and did not run. \
                 Run the command again if it is still needed."
            ),
        ]
    );
}

#[test]
fn a_request_that_the_bot_cannot_post_says_where_the_bot_needs_access() {
    let (mut core, now) = ready_core_with((with_approval().with_log_channel(None), ranked_kept()));
    core.handle(
        bot_access(BotAccess {
            channels: [(OFFICER_CHANNEL, false)].into(),
            ..BotAccess::default()
        }),
        now,
    );
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(
        asked.first(),
        Some(&refused(
            "Demote",
            "Another officer must approve this, but the bot can't post in <#43>. Ask an admin \
             to let the bot view and post there."
        ))
    );
}
