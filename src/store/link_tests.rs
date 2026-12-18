use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::{Invite, Link, Refusal};

const STEVE: &str = "5fe2d4a1b8a54e4f9d7c6b5a4f3e2d1c";

fn link(discord: u64) -> Link {
    Link {
        discord: NonZeroU64::new(discord).unwrap(),
        uuid: format!("{discord:032x}"),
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

#[test]
fn a_link_keeps_its_uuid_across_a_restart() {
    let folder = Folder::new("link-uuid");
    let store = Store::open(&folder.database()).unwrap();
    let steve = Link {
        discord: member(7),
        uuid: STEVE.into(),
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
fn link_refusals_survive_a_restart() {
    let folder = Folder::new("link-refusals");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_refusals, []);
    let refusal = |uuid: &str, member: u64, named: Option<&str>| Refusal {
        uuid: uuid.into(),
        member: self::member(member),
        named: named.map(String::from),
    };
    save(
        &store,
        Part::LinkRefusals(vec![
            refusal(STEVE, 7, None),
            refusal("a1ex", 8, Some("alex.")),
        ]),
    );
    save(
        &store,
        Part::LinkRefusals(vec![refusal("a1ex", 8, Some("alex."))]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).link_refusals,
        [refusal("a1ex", 8, Some("alex."))]
    );
}

#[test]
fn mutes_keep_their_end_across_a_restart() {
    let folder = Folder::new("mutes");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    store
        .save(
            &Part::Mutes(vec![
                (STEVE.into(), Duration::from_secs(3600)),
                ("a1ex".into(), Duration::from_secs(60)),
            ]),
            start,
        )
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).mutes,
        [(STEVE.to_string(), Duration::from_secs(3000))]
    );
}

#[test]
fn given_join_roles_survive_a_restart_by_uuid() {
    let folder = Folder::new("join-roles");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).given_join_roles, []);
    let given = vec![
        (STEVE.to_string(), member(41)),
        (STEVE.to_string(), member(1_402_345_678_901_234_567)),
        ("a1ex".to_string(), member(41)),
    ];
    save(&store, Part::GivenJoinRoles(given.clone()));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).given_join_roles, given);
    save(&store, Part::GivenJoinRoles(vec![given[2].clone()]));
    assert_eq!(kept(&store).given_join_roles, [given[2].clone()]);
}

#[test]
fn invites_keep_their_officer_rank_and_end_across_a_restart() {
    let folder = Folder::new("invites");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.kept(start).invites, []);
    let invite = |uuid: &str, rank: Option<&str>, left: u64| Invite {
        uuid: uuid.into(),
        officer: member(1_234_567_890_123_456_789),
        rank: rank.map(String::from),
        left: Duration::from_secs(left),
    };
    store
        .save(
            &Part::Invites(vec![
                invite(STEVE, Some("Senior Member"), 86_400),
                invite("a1ex", None, 300),
            ]),
            start,
        )
        .unwrap();
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).invites,
        [invite(STEVE, Some("Senior Member"), 85_800)]
    );
}
