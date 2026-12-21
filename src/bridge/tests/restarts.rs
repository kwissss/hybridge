use std::path::PathBuf;

use super::accounts::{forcelink, unlink_slash};
use super::auto_links::mojang;
use super::auto_links::{directory_knows, link, uuid_for};
use super::moderation::{deferred_privately, officer_slash, result, slash_interaction};
use super::roles::{
    MEMBER, OFFICER, PLAIN, VERIFIED, manage_roles, read_members, role, synced_settings,
};
use super::*;
use crate::store::Store;

// The test gets its own folder, so it can run next to the store's tests.
pub(super) struct Folder(pub(super) PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("hybridge-restart-{name}-{}", std::process::id()));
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
    settings().with_demote_approval(true)
}

#[test]
fn a_ban_a_link_and_a_pending_approval_survive_a_restart() {
    let folder = Folder::new("ban");
    let database = folder.0.join("hybridge.db");
    let (mut core, now) = ready_core_with((demote_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let mut actions = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    actions.extend(core.handle(mojang("Steve"), now));
    actions.extend(core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now));
    let asked = core.handle(officer_slash("demote", &["Steve"], "t2"), now);
    let post = MessageRef {
        channel: OFFICER_CHANNEL,
        message: NonZeroU64::new(5000).unwrap(),
    };
    actions.extend(core.handle(posted(&asked, Some(post)), now));
    actions.extend(asked);
    let store = Store::open(&database).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(2)).unwrap();
        }
    }
    drop(store);

    let store = Store::open(&database).unwrap();
    let mut core = Core::new(demote_approval(), store.kept(wall(3)).unwrap());
    let started = core.handle(Event::Tick, now);
    let ended = Action::EditMessage {
        message: post,
        card: answer(
            "Demote",
            "This request ended, because the bridge restarted.",
            YELLOW,
        ),
        enabled: true,
    };
    assert!(started.contains(&ended), "{started:?}");
    assert_eq!(
        core.handle(officer_slash("unban", &["steve"], "t3"), now)[..2],
        [
            deferred_privately("t3"),
            result(
                slash_interaction("t3"),
                "Unban",
                "Lifted the ban of **Steve**.",
                GREEN
            ),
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

// Steve stays linked and loses the verified role that the bridge no longer manages, and Alex
// unlinked, so he loses the roles of his link.
fn removals_before_a_restart(folder: &Folder) -> (Settings, Kept) {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings.clone(), kept));
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    let mut actions = core.handle(unlink_slash(8, "", &[]), now);
    super::panel::open(&mut core, now);
    actions.extend(core.handle(
        super::panel::panel_press("set:discord.verified_role", &[], "b1"),
        now,
    ));
    actions.push(Action::Save(Part::PlayerNames(RowChanges {
        written: directory_knows(&["Steve", "Alex"]),
        removed: vec![],
    })));
    let database = folder.0.join("hybridge.db");
    let store = Store::open(&database).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(2)).unwrap();
        }
    }
    (
        settings.with_verified_role(None),
        store.kept(wall(3)).unwrap(),
    )
}

fn alex_unsynced() -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: NonZeroU64::new(8).unwrap(),
        add: Vec::new(),
        remove: [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec(),
        nickname: None,
        roles_out_of_reach: Vec::new(),
        in_run: false,
        reason: "Role sync no longer gives this role".into(),
    }
}

fn steve_without_verified() -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: NonZeroU64::new(7).unwrap(),
        add: Vec::new(),
        remove: vec![role(VERIFIED)],
        nickname: Some("Steve".into()),
        roles_out_of_reach: Vec::new(),
        in_run: true,
        reason: "Linked to Steve in Minecraft".into(),
    }
}

fn role_syncs(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect()
}

#[test]
fn role_removals_that_wait_for_manage_roles_go_after_a_restart_once_the_bot_gets_it() {
    let folder = Folder::new("removals");
    let (mut core, now) = connected_core_with(removals_before_a_restart(&folder));
    assert_eq!(role_syncs(core.handle(manage_roles(false), now)), []);
    let granted = core.handle(manage_roles(true), now);
    assert!(
        granted.contains(&Action::Save(Part::WaitingRoleRemovals(WaitingRemovals {
            dropped: vec![role(VERIFIED)],
            members: Vec::new(),
        }))),
        "{granted:?}"
    );
    assert_eq!(
        role_syncs(granted),
        [alex_unsynced(), steve_without_verified()]
    );
    let synced = core.handle(
        Event::MemberSynced {
            member: NonZeroU64::new(7).unwrap(),
            outcome: SyncOutcome::Done,
        },
        now,
    );
    assert!(
        synced.contains(&Action::Save(Part::WaitingRoleRemovals(
            WaitingRemovals::default()
        ))),
        "{synced:?}"
    );
}

// Manage Roles came while the bridge was stopped, so Discord's first access already has it.
#[test]
fn role_removals_from_before_a_restart_go_with_the_first_access_that_has_manage_roles() {
    let folder = Folder::new("granted");
    let (mut core, now) = connected_core_with(removals_before_a_restart(&folder));
    assert_eq!(
        role_syncs(core.handle(manage_roles(true), now)),
        [alex_unsynced(), steve_without_verified()]
    );
}

// The role that the bridge no longer manages waits until the sync run that removes it ends, so
// a restart before Steve's answer removes it again.
#[test]
fn a_waiting_role_removal_survives_a_restart_during_its_sync_run() {
    let folder = Folder::new("run");
    let (settings, kept) = removals_before_a_restart(&folder);
    let (mut core, now) = connected_core_with((settings.clone(), kept));
    let granted = core.handle(manage_roles(true), now);
    assert!(granted.contains(&steve_without_verified()), "{granted:?}");
    let store = Store::open(&folder.0.join("hybridge.db")).unwrap();
    for action in granted {
        if let Action::Save(part) = action {
            store.save(&part, wall(4)).unwrap();
        }
    }
    let (mut core, now) = connected_core_with((settings, store.kept(wall(5)).unwrap()));
    assert_eq!(
        role_syncs(core.handle(manage_roles(true), now)),
        [steve_without_verified()]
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
    let private =
        |title: &str, text: &str, color| Response::PrivateCard(answer(title, text, color));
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
            "confirm:600",
            Response::UpdateCard(answer(
                "Expired",
                "This confirmation expired. Run the command again.",
                RED,
            )),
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

// A save holds only the changed names, so the store ends with the directory's names: a new
// answer, a new name, and no forgotten name.
#[test]
fn the_player_directory_survives_a_restart() {
    let folder = Folder::new("directory");
    let database = folder.0.join("hybridge.db");
    let named = |name: &str, at: SystemTime| PlayerName {
        uuid: uuid_for(name),
        name: name.into(),
        at,
    };
    let old = wall(0) - Duration::from_secs(100 * 86_400);
    let store = Store::open(&database).unwrap();
    let earlier = RowChanges {
        written: vec![
            named("Steve", wall(0)),
            named("Alex", old),
            named("Bob", old),
        ],
        removed: vec![],
    };
    store.save(&Part::PlayerNames(earlier), wall(0)).unwrap();
    // Alex's link keeps his stale name, and nothing keeps Bob's.
    let kept = Kept {
        links: vec![link(8, "Alex")],
        ..store.kept(wall(0)).unwrap()
    };
    let mut core = Core::new(settings(), kept);
    let now = Instant::now();
    let mut actions = core.handle(Event::Tick, now);
    actions.extend(core.handle(mojang("Carl"), now + Duration::from_secs(2)));
    let steve = uuid_for("Steve");
    let renamed = format!(r#"{{"id":"{steve}","name":"Stevie"}}"#);
    actions.extend(core.handle(
        fetched(Fetch::NameOfUuid(steve), &renamed),
        now + Duration::from_secs(4),
    ));
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(4)).unwrap();
        }
    }
    drop(store);

    let store = Store::open(&database).unwrap();
    assert_eq!(
        store.kept(wall(5)).unwrap().player_names,
        [
            named("Alex", old),
            named("Carl", wall(2)),
            PlayerName {
                uuid: steve,
                name: "Stevie".into(),
                at: wall(4),
            },
        ]
    );
}

// The levels of Hypixel's answers come back from the store, so the first run after a restart
// fetches no profile.
#[test]
fn skyblock_levels_survive_a_restart() {
    use super::auto_rank_runs::{logged_in, on, read};
    use super::auto_ranks::{profile, rule};
    use super::members_page::fetches;
    let folder = Folder::new("levels");
    let database = folder.0.join("hybridge.db");
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules.clone()));
    let (later, mut actions) = read(&mut core, started, now);
    for (uuid, experience) in [(ALEX, 23_456), (BOB, 1_200)] {
        actions.extend(core.handle(
            fetched(Fetch::Profiles(uuid), &profile(uuid, experience)),
            later,
        ));
    }
    let store = Store::open(&database).unwrap();
    for action in actions {
        if let Action::Save(part) = action {
            store.save(&part, wall(10)).unwrap();
        }
    }
    drop(store);

    let store = Store::open(&database).unwrap();
    let (settings, kept) = on(rules);
    let kept = Kept {
        skyblock_levels: store.kept(wall(11)).unwrap().skyblock_levels,
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, kept));
    let (later, listed) = read(&mut core, started, now);
    assert_eq!(fetches(&listed), Vec::<&Fetch>::new());
    assert_eq!(
        sends_over_time(&mut core, listed, later),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
}
