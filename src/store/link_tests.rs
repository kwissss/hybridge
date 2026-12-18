use super::tests::{Folder, kept, member, save};
use super::*;
use crate::bridge::{Link, OldKind, OldRow, Refusal};

const STEVE: &str = "5fe2d4a1b8a54e4f9d7c6b5a4f3e2d1c";

fn link(discord: u64, minecraft: &str) -> Link {
    Link {
        discord: NonZeroU64::new(discord).unwrap(),
        uuid: format!("{discord:032x}"),
        minecraft: minecraft.into(),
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
        Part::Links(vec![
            link(1_234_567_890_123_456_789, "Steve"),
            link(7, "Alex"),
        ]),
    );
    save(
        &store,
        Part::Links(vec![link(1_234_567_890_123_456_789, "Steve")]),
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        kept(&store).links,
        [link(1_234_567_890_123_456_789, "Steve")]
    );
}

#[test]
fn a_link_keeps_its_uuid_and_name_across_a_restart() {
    let folder = Folder::new("link-uuid");
    let store = Store::open(&folder.database()).unwrap();
    let steve = Link {
        discord: member(7),
        uuid: STEVE.into(),
        minecraft: "Steve".into(),
    };
    save(&store, Part::Links(vec![steve.clone()]));
    save(&store, Part::LinkNotices(vec![steve.clone()]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).links, std::slice::from_ref(&steve));
    assert_eq!(kept(&store).link_notices, [steve]);
}

// Version 13 kept a link without a UUID, a refusal by name, and a mute by UUID or by name.
#[test]
fn rows_from_before_uuids_wait_apart_for_their_conversion() {
    let folder = Folder::new("old-rows");
    let connection = Connection::open(folder.database()).unwrap();
    connection
        .execute_batch(&MIGRATIONS[..13].concat())
        .unwrap();
    connection.pragma_update(None, "user_version", 13).unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO links (discord, minecraft) VALUES (7, 'Steve');
             INSERT INTO links (discord, uuid, minecraft) VALUES (8, '{STEVE}', 'Alex');
             INSERT INTO link_notices (discord, minecraft) VALUES (7, 'Steve');
             INSERT INTO link_refusals (minecraft, discord, named) VALUES ('Steve', 9, 'steve.');
             INSERT INTO mutes (player, until) VALUES ('steve', 1000600);
             INSERT INTO mutes (player, until) VALUES ('{STEVE}', 1003600);
             INSERT INTO mutes (player, until) VALUES ('alex', 1000000);"
        ))
        .unwrap();
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    let alex = Link {
        discord: member(8),
        uuid: STEVE.into(),
        minecraft: "Alex".into(),
    };
    assert_eq!(kept(&store).links, [alex]);
    assert_eq!(kept(&store).link_notices, []);
    assert_eq!(kept(&store).link_refusals, []);
    let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
    assert_eq!(
        store.kept(now).mutes,
        [(STEVE.to_string(), Duration::from_secs(3600))]
    );
    let old = |kind| OldRow {
        name: "Steve".into(),
        kind,
    };
    assert_eq!(
        store.kept(now).old_rows,
        [
            old(OldKind::Link(member(7))),
            old(OldKind::LinkNotice(member(7))),
            old(OldKind::Refusal {
                member: member(9),
                named: Some("steve.".into()),
            }),
            OldRow {
                name: "steve".into(),
                kind: OldKind::Mute(Duration::from_secs(600)),
            },
        ]
    );
    let rows = store.kept(now).old_rows;
    store.save(&Part::OldRows(rows.clone()), now);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.kept(now).old_rows, rows);
    store.save(&Part::OldRows(Vec::new()), now);
    assert_eq!(store.kept(now).old_rows, []);
}

#[test]
fn link_notices_survive_a_restart() {
    let folder = Folder::new("link-notices");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_notices, []);
    save(
        &store,
        Part::LinkNotices(vec![link(7, "Steve"), link(8, "Alex")]),
    );
    save(&store, Part::LinkNotices(vec![link(8, "Alex")]));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(kept(&store).link_notices, [link(8, "Alex")]);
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
    store.save(
        &Part::Mutes(vec![
            (STEVE.into(), Duration::from_secs(3600)),
            ("a1ex".into(), Duration::from_secs(60)),
        ]),
        start,
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.kept(later).mutes,
        [(STEVE.to_string(), Duration::from_secs(3000))]
    );
}
