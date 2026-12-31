use std::io::{Read, pipe};

use super::migration_tests::database_at;
use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::mute_sync::mute;
use crate::bridge::tests::{ALEX, STEVE, player_uuid};
use crate::bridge::{Ban, Invite, Link, Rank, WaitingRemovals};

fn link(discord: u64) -> Link {
    Link {
        discord: NonZeroU64::new(discord).unwrap(),
        uuid: player_uuid(&format!("{discord:032x}")),
    }
}

#[test]
fn links_survive_a_restart() {
    let folder = Folder::new("links");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).links, []);
    // A Discord ID above the range of a JavaScript number keeps every digit.
    save(
        &store,
        Part::Links(vec![link(1_234_567_890_123_456_789), link(7)]),
    );
    save(&store, Part::Links(vec![link(1_234_567_890_123_456_789)]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).links, [link(1_234_567_890_123_456_789)]);
}

// The log lines of a start on the database, and the links that it loads.
fn started(folder: &Folder) -> (String, Vec<Link>) {
    let (mut read, write) = pipe().unwrap();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(Arc::new(write))
        .with_ansi(false)
        .with_target(false)
        .without_time()
        .finish();
    let links = tracing::subscriber::with_default(subscriber, || {
        kept(&Store::open(&folder.database()).unwrap()).links
    });
    let mut lines = String::new();
    read.read_to_string(&mut lines).unwrap();
    (lines, links)
}

#[test]
fn a_start_warns_of_the_links_that_it_cannot_read() {
    let folder = Folder::new("unreadable-link");
    let store = Store::open(&folder.database()).unwrap();
    save(&store, Part::Links(vec![link(7)]));
    drop(store);
    assert_eq!(started(&folder), (String::new(), vec![link(7)]));
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch(
            "INSERT INTO links (discord, uuid) \
             VALUES (8, '00000000-0000-0000-0000-000000000008')",
        )
        .unwrap();
    drop(connection);
    let warning = " WARN left out the rows that cannot be read what=\"links\" rows=1\n";
    assert_eq!(started(&folder), (warning.into(), vec![link(7)]));
}

#[test]
fn a_link_keeps_its_uuid_across_a_restart() {
    let folder = Folder::new("link-uuid");
    let store = Store::open(&folder.database()).unwrap();
    let steve = Link {
        discord: member(7),
        uuid: STEVE,
    };
    save(&store, Part::Links(vec![steve.clone()]));
    save(&store, Part::LinkNotices(vec![steve.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).links, std::slice::from_ref(&steve));
    assert_eq!(kept(&store).link_notices, [steve]);
}

#[test]
fn link_notices_survive_a_restart() {
    let folder = Folder::new("link-notices");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_notices, []);
    save(&store, Part::LinkNotices(vec![link(7), link(8)]));
    save(&store, Part::LinkNotices(vec![link(8)]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_notices, [link(8)]);
}

#[test]
fn mutes_keep_their_end_across_a_restart() {
    let folder = Folder::new("mutes");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    store
        .save(
            &Part::Mutes(vec![mute(STEVE, 3600, &[9, 7]), mute(ALEX, 60, &[8])]),
            start,
        )
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).unwrap().mutes,
        [mute(STEVE, 3000, &[7, 9])]
    );
}

#[test]
fn given_join_roles_survive_a_restart_by_uuid() {
    let folder = Folder::new("join-roles");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).given_join_roles, []);
    let given = vec![
        (STEVE, member(41)),
        (STEVE, member(1_402_345_678_901_234_567)),
        (ALEX, member(41)),
    ];
    save(&store, Part::GivenJoinRoles(given.clone()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).given_join_roles, given);
    save(&store, Part::GivenJoinRoles(vec![given[2]]));
    assert_eq!(kept(&store).given_join_roles, [given[2]]);
}

#[test]
fn role_removals_that_wait_for_manage_roles_survive_a_restart() {
    let folder = Folder::new("waiting-removals");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).waiting_role_removals,
        WaitingRemovals::default()
    );
    let waiting = WaitingRemovals {
        dropped: vec![member(41), member(1_402_345_678_901_234_567)],
        members: vec![
            (member(9), vec![member(43), member(41)], Some(STEVE)),
            (member(1_234_567_890_123_456_789), vec![member(42)], None),
            (member(9), vec![member(42)], None),
        ],
    };
    save(&store, Part::WaitingRoleRemovals(waiting.clone()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).waiting_role_removals, waiting);
    save(
        &store,
        Part::WaitingRoleRemovals(WaitingRemovals::default()),
    );
    assert_eq!(
        kept(&store).waiting_role_removals,
        WaitingRemovals::default()
    );
}

#[test]
fn invites_keep_their_officer_rank_and_end_across_a_restart() {
    let folder = Folder::new("invites");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.kept(start).unwrap().invites, []);
    let invite = |uuid: PlayerUuid, rank: Option<&str>, left: u64| Invite {
        uuid,
        officer: member(1_234_567_890_123_456_789),
        rank: rank.map(Rank::from),
        left: Duration::from_secs(left),
    };
    store
        .save(
            &Part::Invites(vec![
                invite(STEVE, Some("Senior Member"), 86_400),
                invite(ALEX, None, 300),
            ]),
            start,
        )
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).unwrap().invites,
        [invite(STEVE, Some("Senior Member"), 85_800)]
    );
}

#[test]
fn a_database_from_before_the_accounts_gives_the_bans_and_mutes_their_links() {
    let folder = Folder::new("migrate-accounts");
    let entry = (MIGRATIONS.iter())
        .position(|entry| entry.contains("CREATE TABLE ban_accounts"))
        .expect("the entry that adds the accounts");
    let [unmuted, unlinked] = [9, 10].map(|account| link(account).uuid);
    let connection = database_at(&folder, entry);
    connection
        .execute_batch(&format!(
            "INSERT INTO links (discord, uuid) VALUES (7, '{STEVE}'), (8, '{ALEX}'), (9, '{unmuted}');
             INSERT INTO bans (uuid, reason, officer, at, left_to_officer, place)
             VALUES ('{STEVE}', 'griefing', 3, 0, 0, 0), ('{unlinked}', 'griefing', 3, 0, 0, 1);
             INSERT INTO mutes (uuid, until, place) VALUES ('{ALEX}', 60, 0), ('{unlinked}', 60, 1);"
        ))
        .unwrap();
    drop(connection);
    let state = kept(&Store::open(&folder.database()).unwrap());
    let banned = |uuid: PlayerUuid, accounts: &[u64]| Ban {
        uuid,
        reason: "griefing".into(),
        officer: member(3),
        at: UNIX_EPOCH,
        until: None,
        left_to_officer: false,
        accounts: accounts.iter().map(|&account| member(account)).collect(),
    };
    assert_eq!(state.bans, [banned(STEVE, &[7]), banned(unlinked, &[])]);
    assert_eq!(state.mutes, [mute(ALEX, 60, &[8]), mute(unlinked, 60, &[])]);
    assert_eq!(state.links.len(), 3);
}
