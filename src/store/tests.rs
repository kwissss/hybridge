use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::*;
use crate::bridge::{
    DailyLimit, Departure, JoinDate, Kick, MessageRef, MotdSchedule, Offer, OldKind, OldRow,
    PendingApproval, PlayerName,
};

// Each test gets its own folder, so the tests can run at the same time.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("hybridge-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn database(&self) -> PathBuf {
        self.0.join("hybridge.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const STEVE: &str = "5fe2d4a1b8a54e4f9d7c6b5a4f3e2d1c";

fn link(discord: u64, minecraft: &str) -> Link {
    Link {
        discord: NonZeroU64::new(discord).unwrap(),
        uuid: format!("{discord:032x}"),
        minecraft: minecraft.into(),
    }
}

fn member(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

#[test]
fn links_survive_a_restart() {
    let folder = Folder::new("links");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.links(), []);
    // A Discord ID above the range of a JavaScript number keeps every digit.
    store.save_links(&[link(1_234_567_890_123_456_789, "Steve"), link(7, "Alex")]);
    store.save_links(&[link(1_234_567_890_123_456_789, "Steve")]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.links(), [link(1_234_567_890_123_456_789, "Steve")]);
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
    store.save_links(std::slice::from_ref(&steve));
    store.save_link_notices(std::slice::from_ref(&steve));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.links(), std::slice::from_ref(&steve));
    assert_eq!(store.link_notices(), [steve]);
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
    assert_eq!(store.links(), [alex]);
    assert_eq!(store.link_notices(), []);
    assert_eq!(store.link_refusals(), []);
    let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
    assert_eq!(
        store.mutes(now),
        [(STEVE.to_string(), Duration::from_secs(3600))]
    );
    let old = |kind| OldRow {
        name: "Steve".into(),
        kind,
    };
    assert_eq!(
        store.old_rows(now),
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
    store.forget_old_rows("STEVE");
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.old_rows(now), []);
}

#[test]
fn link_notices_survive_a_restart() {
    let folder = Folder::new("link-notices");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.link_notices(), []);
    store.save_link_notices(&[link(7, "Steve"), link(8, "Alex")]);
    store.save_link_notices(&[link(8, "Alex")]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.link_notices(), [link(8, "Alex")]);
}

#[test]
fn link_refusals_survive_a_restart() {
    let folder = Folder::new("link-refusals");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.link_refusals(), []);
    let refusal = |uuid: &str, member: u64, named: Option<&str>| Refusal {
        uuid: uuid.into(),
        member: self::member(member),
        named: named.map(String::from),
    };
    store.save_link_refusals(&[refusal(STEVE, 7, None), refusal("a1ex", 8, Some("alex."))]);
    store.save_link_refusals(&[refusal("a1ex", 8, Some("alex."))]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.link_refusals(), [refusal("a1ex", 8, Some("alex."))]);
}

#[test]
fn mutes_keep_their_end_across_a_restart() {
    let folder = Folder::new("mutes");
    let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let store = Store::open(&folder.database()).unwrap();
    store.save_mutes(
        &[
            (STEVE.into(), Duration::from_secs(3600)),
            ("a1ex".into(), Duration::from_secs(60)),
        ],
        start,
    );
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    let later = start + Duration::from_secs(600);
    assert_eq!(
        store.mutes(later),
        [(STEVE.to_string(), Duration::from_secs(3000))]
    );
}

#[test]
fn bans_survive_a_restart() {
    let folder = Folder::new("bans");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.bans(), []);
    let ban = |uuid: &str, player: &str, until: Option<u64>| Ban {
        uuid: uuid.into(),
        player: player.into(),
        reason: "griefing".into(),
        officer: member(1_234_567_890_123_456_789),
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        until: until.map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds)),
    };
    let steve = ban("8667ba71b85a4004af54457a9734eed7", "Steve", None);
    let alex = ban(
        "ec561538f3fd461daff5086b22154bce",
        "Alex",
        Some(1_702_592_000),
    );
    store.save_bans(std::slice::from_ref(&steve));
    store.save_bans(&[steve.clone(), alex.clone()]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.bans(), [steve, alex]);
}

#[test]
fn inactivity_notices_survive_a_restart() {
    let folder = Folder::new("inactivity");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.inactivity_notices(), []);
    let notice = |id: u64, reason: &str, until: u64| InactivityNotice {
        member: member(id),
        reason: reason.into(),
        until: UNIX_EPOCH + Duration::from_secs(until),
    };
    let steve = notice(1_234_567_890_123_456_789, "vacation", 1_702_592_000);
    let alex = notice(8, "", 1_702_600_000);
    store.save_inactivity_notices(std::slice::from_ref(&steve));
    store.save_inactivity_notices(&[steve.clone(), alex.clone()]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.inactivity_notices(), [steve, alex]);
}

#[test]
fn limit_uses_survive_a_restart() {
    let folder = Folder::new("limit-uses");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.limit_uses(), []);
    let used = |limit: DailyLimit, seconds: u64| LimitUse {
        officer: member(1_234_567_890_123_456_789),
        limit,
        at: UNIX_EPOCH + Duration::from_secs(seconds),
    };
    let kick = used(DailyLimit::Kick, 1_700_000_000);
    let mute = used(DailyLimit::Mute, 1_700_000_100);
    let ban = used(DailyLimit::Ban, 1_700_000_200);
    store.save_limit_uses(std::slice::from_ref(&kick));
    store.save_limit_uses(&[mute.clone(), ban.clone(), kick.clone()]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.limit_uses(), [mute, ban, kick]);
}

#[test]
fn pending_approval_requests_survive_a_restart() {
    let folder = Folder::new("approvals");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.pending_approvals(), []);
    let pending = |message: u64, command: &str, player: &str| PendingApproval {
        post: MessageRef {
            channel: member(1_234_567_890_123_456_789),
            message: member(message),
        },
        officer: member(7),
        command: command.into(),
        player: player.into(),
    };
    let kick = pending(1, "/kick Steve spam", "Steve");
    let ban = pending(2, "/ban Alex griefing 7d", "Alex");
    store.save_pending_approvals(std::slice::from_ref(&kick));
    store.save_pending_approvals(&[ban.clone(), kick.clone()]);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.pending_approvals(), [ban, kick]);
    store.save_pending_approvals(&[]);
    assert_eq!(store.pending_approvals(), []);
}

#[test]
fn the_microsoft_token_is_replaced_and_kept() {
    let folder = Folder::new("token");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token(), None);
    store.save_microsoft_token("first");
    store.save_microsoft_token("second");
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.microsoft_token().as_deref(), Some("second"));
}

#[test]
fn a_setting_change_keeps_the_value_and_a_history_row() {
    let folder = Folder::new("settings");
    let store = Store::open(&folder.database()).unwrap();
    let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let set = Change {
        at,
        member: member(42),
        setting: "discord.officer_channel".into(),
        old: None,
        new: Some("55".into()),
    };
    let reset = Change {
        at: at + Duration::from_secs(60),
        old: Some("55".into()),
        new: None,
        ..set.clone()
    };
    let prefix = Change {
        setting: "commands.prefix".into(),
        new: Some("?".into()),
        ..set.clone()
    };
    store.change_setting(&set);
    store.change_setting(&prefix);
    assert_eq!(
        store.settings(),
        [
            ("commands.prefix".to_string(), "?".to_string()),
            ("discord.officer_channel".to_string(), "55".to_string()),
        ]
    );
    store.change_setting(&reset);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.settings(),
        [("commands.prefix".to_string(), "?".to_string())]
    );
    assert_eq!(store.history(2), [reset, prefix]);
}

#[test]
fn a_refreshed_token_replaces_only_the_token_it_came_from() {
    let folder = Folder::new("token-refresh");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("old");
    store.replace_microsoft_token("old", "refreshed");
    assert_eq!(store.microsoft_token().as_deref(), Some("refreshed"));
    // A /logout between the read and the refresh cleared the token.
    store.clear_microsoft_token();
    store.replace_microsoft_token("refreshed", "late");
    assert_eq!(store.microsoft_token(), None);
}

#[test]
fn a_database_from_a_newer_version_stops_the_start() {
    let folder = Folder::new("newer");
    drop(Store::open(&folder.database()).unwrap());
    let connection = Connection::open(folder.database()).unwrap();
    connection.pragma_update(None, "user_version", 15).unwrap();
    drop(connection);
    let Err(err) = Store::open(&folder.database()) else {
        panic!("a newer database opened");
    };
    assert_eq!(
        err.to_string(),
        "/config/hybridge.db has schema version 15, but this Hybridge knows only up to 14. A \
         newer Hybridge wrote it, so start that version again."
    );
}

#[test]
fn only_the_bridge_user_can_read_the_database() {
    let folder = Folder::new("mode");
    let store = Store::open(&folder.database()).unwrap();
    store.save_microsoft_token("secret");
    let mode = std::fs::metadata(folder.database())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn last_seen_survives_a_restart_and_follows_the_uuid() {
    let folder = Folder::new("last-seen");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.last_seen(), []);
    let seen = |uuid: &str, name: &str, at: u64| Seen {
        uuid: uuid.into(),
        name: name.into(),
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let steve = "8667ba71b85a4004af54457a9734eed7";
    let polarblunk = "02dc5178f7ec425484011a57a7442a2f";
    store.save_seen(&seen(steve, "Steve", 1_700_000_000));
    store.save_seen(&seen(polarblunk, "PolarBlunk", 1_700_000_100));
    store.save_seen(&seen(steve, "Steve2", 1_700_000_200));
    store.forget_seen(polarblunk);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.last_seen(), [seen(steve, "Steve2", 1_700_000_200)]);
}

#[test]
fn player_names_survive_a_restart_and_a_name_has_one_uuid() {
    let folder = Folder::new("player-names");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.player_names(), []);
    let named = |uuid: &str, name: &str, at: u64| PlayerName {
        uuid: uuid.into(),
        name: name.into(),
        at: UNIX_EPOCH + Duration::from_secs(at),
    };
    let steve = "8667ba71b85a4004af54457a9734eed7";
    let polarblunk = "02dc5178f7ec425484011a57a7442a2f";
    let other = "0123456789abcdef0123456789abcdef";
    store.save_player_name(&named(steve, "Steve", 1_700_000_000));
    store.save_player_name(&named(polarblunk, "PolarBlunk", 1_700_000_100));
    store.save_player_name(&named(steve, "Alex", 1_700_000_200));
    // The name PolarBlunk moved to another player.
    store.save_player_name(&named(other, "polarblunk", 1_700_000_300));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.player_names(),
        [
            named(steve, "Alex", 1_700_000_200),
            named(other, "polarblunk", 1_700_000_300)
        ]
    );
}

#[test]
fn the_waitlist_survives_a_restart() {
    let folder = Folder::new("waitlist");
    let store = Store::open(&folder.database()).unwrap();
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(store.waitlist(now), WaitlistState::default());
    let sign_up = MessageRef {
        channel: member(50),
        message: member(1_234_567_890_123_456_789),
    };
    let offer = |player: &str, left: u64, dm| Offer {
        member: member(6),
        player: player.into(),
        uuid: Some("8667ba71b85a4004af54457a9734eed7".into()),
        left: Duration::from_secs(left),
        dm,
    };
    let waitlist = WaitlistState {
        queue: vec![member(9), member(7), member(8)],
        sign_up: Some(sign_up),
        offers: vec![offer("Steve", 3600, Some(sign_up))],
    };
    store.save_waitlist(&waitlist, now);
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    // A restart 10 minutes later leaves 50 minutes of the offer.
    let later = now + Duration::from_secs(600);
    assert_eq!(
        store.waitlist(later),
        WaitlistState {
            offers: vec![offer("Steve", 3000, Some(sign_up))],
            ..waitlist.clone()
        }
    );
    assert_eq!(
        store.waitlist(now + Duration::from_secs(7200)).offers,
        [offer("Steve", 0, Some(sign_up))],
        "an offer that ended while the bridge was off"
    );
    store.save_waitlist(&WaitlistState::default(), now);
    assert_eq!(store.waitlist(now), WaitlistState::default());
}

#[test]
fn the_motd_schedule_survives_a_restart() {
    let folder = Folder::new("motd-schedule");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.motd_schedule(), None);
    let at = |seconds: u64| UNIX_EPOCH + Duration::from_secs(seconds);
    let scheduled = MotdSchedule {
        lines: vec!["Event at 8!".into(), "Bring: a sword".into()],
        start: at(1_700_000_000),
        end: Some(at(1_700_003_600)),
        officer: member(1_234_567_890_123_456_789),
        previous: None,
    };
    store.save_motd_schedule(Some(&scheduled));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.motd_schedule().as_ref(), Some(&scheduled));
    // A started schedule without an end, whose MOTD before was empty.
    let started = MotdSchedule {
        end: None,
        previous: Some(Vec::new()),
        ..scheduled.clone()
    };
    store.save_motd_schedule(Some(&started));
    assert_eq!(store.motd_schedule(), Some(started));
    let restored = MotdSchedule {
        previous: Some(vec!["Welcome!".into()]),
        ..scheduled
    };
    store.save_motd_schedule(Some(&restored));
    assert_eq!(store.motd_schedule(), Some(restored));
    store.save_motd_schedule(None);
    assert_eq!(store.motd_schedule(), None);
}

#[test]
fn join_dates_survive_a_restart_by_uuid() {
    let folder = Folder::new("join-dates");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.join_dates(), []);
    let date = |uuid: &str, joined: u64, celebrated: Option<u64>| JoinDate {
        uuid: uuid.into(),
        joined: UNIX_EPOCH + Duration::from_secs(joined),
        celebrated: celebrated.map(|at| UNIX_EPOCH + Duration::from_secs(at)),
    };
    let steve = "8667ba71b85a4004af54457a9734eed7";
    let polarblunk = "02dc5178f7ec425484011a57a7442a2f";
    store.save_join_date(&date(steve, 1_700_000_000, None));
    store.save_join_date(&date(polarblunk, 1_600_000_000, None));
    store.save_join_date(&date(steve, 1_700_000_000, Some(1_731_546_000)));
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(
        store.join_dates(),
        [
            date(steve, 1_700_000_000, Some(1_731_546_000)),
            date(polarblunk, 1_600_000_000, None)
        ]
    );
}

#[test]
fn departures_keep_every_row_across_a_restart() {
    let folder = Folder::new("departures");
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.departures(), []);
    let steve = "8667ba71b85a4004af54457a9734eed7";
    let departure = |name: &str, at: u64, kick: Option<Kick>| Departure {
        uuid: steve.into(),
        name: name.into(),
        at: UNIX_EPOCH + Duration::from_secs(at),
        kick,
    };
    let rows = [
        departure("Steve", 1_600_000_000, None),
        departure(
            "Steve",
            1_650_000_000,
            Some(Kick::Game { by: "Boss".into() }),
        ),
        departure(
            "NewSteve",
            1_700_000_000,
            Some(Kick::Discord {
                officer: member(1_234_567_890_123_456_789),
                reason: "spam".into(),
            }),
        ),
    ];
    for row in &rows {
        store.save_departure(row);
    }
    drop(store);
    let store = Store::open(&folder.database()).unwrap();
    assert_eq!(store.departures(), rows);
}
