use super::approvals::{SECOND_OFFICER, press_by, told, with_approval};
use super::moderation::{OFFICER, officer_slash, refused_officer};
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
            known(
                Action::EditMessage {
                    message: post(),
                    card: untitled(
                        "### This request ended\n**Command** · /demote Steve\nThe bridge restarted, so the command did not run.\n-# Requested by <@7>",
                        YELLOW
                    ),
                    enabled: false,
                    pings: Vec::new(),
                },
                STEVE
            ),
            log_entry(
                "⌨️",
                "Request expired",
                YELLOW,
                Some(STEVE),
                &[
                    ("Command", "/demote Steve"),
                    ("By", "<@7>"),
                    ("Reason", "The bridge restarted")
                ],
                0
            ),
            told(&[
                "### Your request in the guild ended\nThe bridge restarted, so `/demote Steve` didn't run. If it's still needed, run it again."
            ]),
            Action::Save(Part::PendingApprovals(vec![])),
            Action::Save(Part::Downtimes(vec![Downtime {
                since: wall(0),
                until: None,
                clean_stop: false,
            }])),
        ]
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
        actions.contains(&log_entry(
            "⌨️",
            "Request expired",
            YELLOW,
            None,
            &[
                ("Command", "/kick Bob spam"),
                ("By", "<@7>"),
                ("Reason", "The bridge restarted")
            ],
            0
        )),
        "{actions:?}"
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
        Some(&refused_officer(
            "Another officer must approve this, but the bot can't post in <#43>. Ask an admin \
             to let the bot view and post there."
        ))
    );
}
