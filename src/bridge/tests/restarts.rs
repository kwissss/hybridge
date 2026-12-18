use std::path::PathBuf;

use super::accounts::{forcelink, unlink_slash};
use super::auto_links::mojang;
use super::moderation::{deferred_privately, officer_slash, result};
use super::*;
use crate::store::Store;

// The test gets its own folder, so it can run next to the store's tests.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("hybridge-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn demote_approval() -> Settings {
    Settings {
        demote_approval: true,
        ..settings()
    }
}

#[test]
fn a_ban_a_link_and_a_pending_approval_survive_a_restart() {
    let folder = Folder::new();
    let database = folder.0.join("hybridge.db");
    let (mut core, now) = ready_core_with(demote_approval());
    let mut actions = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    actions.extend(core.handle(mojang("Steve"), now));
    actions.extend(core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now));
    actions.extend(core.handle(officer_slash("demote", &["Steve"], "t2"), now));
    let request = actions
        .iter()
        .find_map(|action| match action {
            Action::PostApprovalRequest { request, .. } => Some(*request),
            _ => None,
        })
        .expect("the demotion waits for a second officer");
    let post = MessageRef {
        channel: OFFICER_CHANNEL,
        message: NonZeroU64::new(5000).unwrap(),
    };
    let posted = Event::ApprovalRequestPosted {
        request,
        message: Some(post),
    };
    actions.extend(core.handle(posted, now));
    let store = Store::open(&database).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(2));
        }
    }
    drop(store);

    let store = Store::open(&database).unwrap();
    let mut core = Core::new(demote_approval(), store.kept(wall(3)));
    let started = core.handle(Event::Tick, now);
    let ended = Action::EditPost {
        message: post,
        embed: answer(
            "Demote",
            "This request ended, because the bridge restarted.",
            YELLOW,
        ),
    };
    assert!(started.contains(&ended), "{started:?}");
    assert_eq!(
        core.handle(officer_slash("unban", &["steve"], "t3"), now)[..2],
        [
            deferred_privately("t3"),
            result("t3", "Unban", "Lifted the ban of **Steve**.", GREEN),
        ]
    );
    assert_eq!(
        core.handle(unlink_slash(7, "", &[]), now)[0],
        reply(
            "t9",
            answer("Unlink", "The link to Steve is removed.", GREEN),
            true
        )
    );
}

// Discord keeps the buttons of posts from before a restart, so their IDs stay as they were.
#[test]
fn a_button_from_before_a_restart_reaches_its_feature() {
    use super::auto_links::press;
    use super::waitlist::{open_waitlist, state};
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            settings,
            Kept {
                waitlist: state(&[8], kept.waitlist.sign_up),
                ..kept
            },
        )
    });
    let private = |title: &str, text: &str, color| Response::Embed {
        embed: answer(title, text, color),
        ephemeral: true,
    };
    let cases = [
        (
            "waitlist:leave",
            private("Waitlist", "You left the waitlist.", GREEN),
        ),
        (
            "offer:later",
            private("Waitlist", "You have no offer now.", RED),
        ),
        (
            "unlink:9",
            private(
                "Unlink",
                "This button is for <@9>. Run /unlink to remove your own link.",
                RED,
            ),
        ),
        (
            "join-accept:Steve",
            private("Accept", "Only officers can accept join requests.", RED),
        ),
        (
            "approve:123",
            private(
                "Approval",
                "Only officers and admins can answer this request.",
                RED,
            ),
        ),
        (
            "deny:123",
            private(
                "Approval",
                "Only officers and admins can answer this request.",
                RED,
            ),
        ),
        (
            "member:kick:Steve",
            private("Not allowed", "Only officers can use /kick.", RED),
        ),
        (
            "confirm:600",
            Response::Update {
                embed: answer(
                    "Expired",
                    "This confirmation expired. Run the command again.",
                    RED,
                ),
            },
        ),
    ];
    for (id, response) in cases {
        assert_eq!(
            core.handle(press(id, 8), now).first(),
            Some(&Action::Respond {
                interaction: interaction("b1"),
                response,
            }),
            "{id}"
        );
    }
}
