use std::io::{Read, pipe};

use super::migration_tests::database_at;
use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::tests::{ALEX, STEVE, player_uuid};
use crate::bridge::{Invite, Link, Rank, WaitingRemovals};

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

// SQLite leaves deleted rows readable in the file unless it overwrites them.
#[test]
fn a_database_of_version_14_loses_the_refused_links_and_the_setting_also_from_the_file() {
    let folder = Folder::new("migrate-link-refusals");
    let connection = database_at(&folder, 14);
    connection
        .execute_batch(&format!(
            "INSERT INTO settings (key, value) VALUES
             ('commands.prefix', '?'), ('discord.auto_link', 'false'), ('soopy.prefix', '.');
             INSERT INTO links (discord, uuid) VALUES (7, '{STEVE}');
             INSERT INTO link_notices (discord, uuid) VALUES (7, '{STEVE}');
             INSERT INTO link_refusals (uuid, discord, named, place)
             VALUES ('{ALEX}', 8, 'harbor.moth', 0), ('{STEVE}', 9, 'quill.moth', 1);"
        ))
        .unwrap();
    drop(connection);
    let in_file = || {
        let bytes = std::fs::read(folder.database()).unwrap();
        [
            "discord.auto_link",
            ALEX.as_str(),
            "harbor.moth",
            "quill.moth",
        ]
        .map(|text| {
            bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes())
        })
    };
    assert_eq!(in_file(), [true; 4]);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(in_file(), [false; 4]);
    let mut settings = store.settings().unwrap();
    settings.sort();
    assert_eq!(
        settings,
        [("commands.prefix", "?"), ("soopy.prefix", ".")]
            .map(|(key, value)| (key.to_string(), value.to_string()))
    );
    let steve = Link {
        discord: member(7),
        uuid: STEVE,
    };
    assert_eq!(kept(&store).links, std::slice::from_ref(&steve));
    assert_eq!(kept(&store).link_notices, [steve]);
}

#[test]
fn mutes_keep_their_end_across_a_restart() {
    let folder = Folder::new("mutes");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    store
        .save(
            &Part::Mutes(vec![
                (STEVE, Duration::from_secs(3600)),
                (ALEX, Duration::from_secs(60)),
            ]),
            start,
        )
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).unwrap().mutes,
        [(STEVE, Duration::from_secs(3000))]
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
